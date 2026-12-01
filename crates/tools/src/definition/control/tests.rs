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

use crate::definition::{Control, ControlError, ControlKind, MAX_POINTS};
use crate::testing::definition::{DEFINITION, PAGE};
use crate::values::ControlValue;

fn control(id: &str) -> &'static Control {
    DEFINITION.control(id).unwrap()
}

#[test]
fn an_unported_option_is_refused_as_a_value() {
    let mode = PAGE.control("mode").unwrap();
    assert_eq!(mode.check(&ControlValue::Choice(1)), Ok(()));
    let unported = ControlError::Unported {
        control: "mode",
        option: "neural",
    };
    assert_eq!(mode.check(&ControlValue::Choice(2)), Err(unported.clone()));
    // Whether typed, as the CLI takes it, or read from an edit.
    let typed = mode.parse("neural").unwrap();
    assert_eq!(mode.check(&typed), Err(unported.clone()));
    assert_eq!(mode.clamp(ControlValue::Choice(2)), Err(unported));
}

#[test]
fn a_control_not_ported_takes_only_its_default() {
    let unported = |kind| Control {
        id: "hold",
        kind,
        unit: None,
        unported: true,
    };
    let refused = ControlError::NotPorted { control: "hold" };
    let not_ported = Err(refused.clone());
    let level = unported(ControlKind::Number {
        min: -18.0,
        max: 18.0,
        step: 0.1,
        default: -4.0,
    });
    assert_eq!(level.check(&ControlValue::Number(-4.0)), Ok(()));
    assert_eq!(level.check(&ControlValue::Number(-3.9)), not_ported);
    // Whether typed, as the CLI takes it, or read from an edit, clamped first.
    assert_eq!(level.check(&level.parse("0").unwrap()), not_ported);
    assert_eq!(level.clamp(ControlValue::Number(40.0)), Err(refused));
    // Its kind still comes first.
    assert!(matches!(
        level.check(&ControlValue::Bool(true)),
        Err(ControlError::WrongKind { .. })
    ));
    let toggle = unported(ControlKind::Bool { default: false });
    assert_eq!(toggle.check(&ControlValue::Bool(false)), Ok(()));
    assert_eq!(toggle.check(&ControlValue::Bool(true)), not_ported);
}

#[test]
fn a_mode_s_rows_show_for_the_values_it_names() {
    let mode = PAGE.control("mode").unwrap();
    let laplacian = ControlValue::Choice(1);
    assert!(mode.is_one_of(&laplacian, &["laplacian", "neural"]));
    assert!(!mode.is_one_of(&laplacian, &["bilateral"]));
    let smooth = PAGE.control("smooth").unwrap();
    assert!(smooth.is_one_of(&ControlValue::Bool(true), &["true"]));
    assert!(!smooth.is_one_of(&ControlValue::Bool(false), &["true"]));
}

#[test]
fn values_out_of_range_or_of_another_kind_are_refused() {
    let exposure = control("exposure");
    assert!(exposure.check(&ControlValue::Number(4.0)).is_ok());
    assert!(matches!(
        exposure.check(&ControlValue::Number(4.01)),
        Err(ControlError::OutOfRange { .. })
    ));
    assert!(exposure.check(&ControlValue::Number(f32::NAN)).is_err());
    assert!(matches!(
        exposure.check(&ControlValue::Bool(true)),
        Err(ControlError::WrongKind { .. })
    ));
    assert!(control("mode").check(&ControlValue::Choice(2)).is_err());
    let curve = control("curve");
    let full: Vec<[f32; 2]> = (1..=MAX_POINTS).map(|k| [k as f32 * 0.05, 0.5]).collect();
    let mut over = full.clone();
    over.push([0.97, 0.5]);
    // The ends are the curve's: a point at either, or closer to one than the gap.
    for points in [
        vec![[0.0, 0.0]],
        vec![[1.0, 1.0]],
        vec![[0.002, 0.5]],
        vec![[0.998, 0.5]],
        vec![[0.5, 0.0], [0.4, 1.0]],
        vec![[0.5, 1.5]],
        vec![[0.5, 0.5], [0.502, 0.5]],
        over,
    ] {
        assert!(
            curve.check(&ControlValue::Points(points.clone())).is_err(),
            "{points:?}"
        );
    }
    for points in [Vec::new(), vec![[0.0025, 0.0]], vec![[0.5, 0.5]], full] {
        assert!(
            curve.check(&ControlValue::Points(points.clone())).is_ok(),
            "{points:?}"
        );
    }
}

#[test]
fn text_reads_back_exactly() {
    for (id, value) in [
        ("exposure", ControlValue::Number(0.1 + 0.2)),
        ("exposure", ControlValue::Number(-2.999_999_8)),
        ("mode", ControlValue::Choice(1)),
        ("preserve", ControlValue::Bool(false)),
        (
            "curve",
            ControlValue::Points(vec![[0.25, 0.2], [0.75, 0.8]]),
        ),
        ("curve", ControlValue::Points(Vec::new())),
    ] {
        let control = control(id);
        let text = control.text(&value);
        assert_eq!(control.parse(&text), Ok(value), "{id}: {text}");
    }
    assert_eq!(control("mode").text(&ControlValue::Choice(1)), "hard");
    assert_eq!(control("mode").parse("1"), Ok(ControlValue::Choice(1)));
    assert_eq!(
        control("curve").text(&ControlValue::Points(vec![[0.0, 0.0], [0.5, 0.25]])),
        "0,0 0.5,0.25"
    );
    assert!(control("curve").parse("0,0 0.5").is_err());
    assert!(control("mode").parse("medium").is_err());
}

#[test]
fn a_saved_value_out_of_range_is_clamped() {
    let exposure = control("exposure");
    assert_eq!(
        exposure.clamp(ControlValue::Number(9.0)),
        Ok(ControlValue::Number(4.0))
    );
    assert!(exposure.clamp(ControlValue::Number(f32::NAN)).is_err());
    assert_eq!(
        control("curve").clamp(ControlValue::Points(vec![[0.25, -0.1], [0.75, 1.2]])),
        Ok(ControlValue::Points(vec![[0.25, 0.0], [0.75, 1.0]]))
    );
    // A point brought onto an end is still refused.
    assert!(
        control("curve")
            .clamp(ControlValue::Points(vec![[-0.1, 0.0]]))
            .is_err()
    );
    assert!(control("mode").clamp(ControlValue::Choice(5)).is_err());
}
