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

use crate::definition::{Control, ControlError, ControlKind, Curve, MAX_POINTS};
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
    let full: Vec<[f32; 2]> = (0..MAX_POINTS).map(|k| [k as f32 * 0.05, 0.5]).collect();
    let mut over = full.clone();
    over.push([0.97, 0.5]);
    // Its ends are points like the rest, so a curve holds two at least.
    for points in [
        Vec::new(),
        vec![[0.5, 0.5]],
        vec![[0.0, 0.0], [0.002, 0.5]],
        vec![[0.5, 0.0], [0.4, 1.0]],
        vec![[0.0, 0.0], [0.5, 1.5]],
        vec![[0.5, 0.5], [0.502, 0.5]],
        over,
    ] {
        assert!(
            curve.check(&ControlValue::Points(points.clone())).is_err(),
            "{points:?}"
        );
    }
    for points in [
        vec![[0.0, 0.0], [1.0, 1.0]],
        vec![[0.0, 0.0], [0.0025, 0.0]],
        vec![[0.4, 0.5], [0.6, 0.5]],
        full,
    ] {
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
        ("curve", ControlValue::Points(vec![[0.0, 0.1], [1.0, 0.9]])),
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
    // A point brought within the gap of the one before it is still refused, as is one
    // point alone.
    assert!(
        control("curve")
            .clamp(ControlValue::Points(vec![[-0.1, 0.0], [0.0, 0.5]]))
            .is_err()
    );
    assert!(
        control("curve")
            .clamp(ControlValue::Points(vec![[0.5, 0.5]]))
            .is_err()
    );
    assert!(control("mode").clamp(ControlValue::Choice(5)).is_err());
}

/// A text control of at most 8 bytes, empty by default.
static NAME: Control = Control::text_of("name", "", 8);

/// A text control holds its text as it is, refused past its most bytes or with a control
/// character, and a saved one too long is cut on a character's boundary (decision 169).
#[test]
fn a_text_is_kept_as_it_is_within_its_most_bytes() {
    assert_eq!(NAME.default(), ControlValue::Text(String::new()));
    let text = |text: &str| ControlValue::Text(text.to_owned());
    for given in ["", " Ricoh ", "123456é", "Näme"] {
        assert_eq!(NAME.check(&text(given)), Ok(()), "{given:?}");
        assert_eq!(NAME.parse(given), Ok(text(given)), "{given:?}");
        assert_eq!(NAME.text(&text(given)), given);
    }
    assert_eq!(
        NAME.check(&text("1234567é")),
        Err(ControlError::TooLong {
            control: "name",
            bytes: 9,
            max_bytes: 8
        })
    );
    assert!(matches!(
        NAME.check(&text("a\tb")),
        Err(ControlError::Invalid { .. })
    ));
    assert!(matches!(
        NAME.check(&ControlValue::Number(1.0)),
        Err(ControlError::WrongKind { .. })
    ));
    assert_eq!(NAME.clamp(text("1234567é")), Ok(text("1234567")));
    assert_eq!(NAME.clamp(text("123456789")), Ok(text("12345678")));
    assert!(NAME.clamp(text("a\nb")).is_err());
}

/// Rotate and Perspective's `log2_curve` (`ashift.c`), as its tool restates it for its
/// aspect adjust: SET `log2(p · 1.5 + 0.5) / 2 + 0.5`, GET `(2^(2p − 1) − 0.5) / 1.5`, its
/// exponent in double.
fn log2_set(p: f32) -> f32 {
    (p * 1.5 + 0.5).log2() / 2.0 + 0.5
}

fn log2_get(p: f32) -> f32 {
    (((f64::from(p) * 2.0 - 1.0) as f32).exp2() - 0.5) / 1.5
}

const LOG2: Curve = Curve::Custom {
    set: log2_set,
    get: log2_get,
};

/// A curve's SET or GET as darktable writes it, in double.
type Restated = dyn Fn(f64) -> f64;

/// 0 to 1 by hundredths.
fn along() -> impl Iterator<Item = f32> {
    (0..=100u8).map(|i| f32::from(i) / 100.0)
}

#[test]
fn each_curve_is_darktable_s_and_its_own_inverse() {
    // darktable's `_curve_log10`: SET `log10(p · 999 + 1) / 3`, GET `(10^(3p) − 1) / 999`.
    let log_set = |p: f64| (p * 999.0 + 1.0).log10() / 3.0;
    let log_get = |p: f64| (10f64.powf(3.0 * p) - 1.0) / 999.0;
    let log2_set = |p: f64| (p * 1.5 + 0.5).log2() / 2.0 + 0.5;
    let log2_get = |p: f64| (2f64.powf(2.0 * p - 1.0) - 0.5) / 1.5;
    let linear = |p: f64| p;
    let curves: [(Curve, &Restated, &Restated); 3] = [
        (Curve::Linear, &linear, &linear),
        (Curve::Log10, &log_set, &log_get),
        (LOG2, &log2_set, &log2_get),
    ];
    let close = |a: f32, b: f64| (f64::from(a) - b).abs() < 1e-6;
    for (curve, set, get) in curves {
        for p in along() {
            let at = f64::from(p);
            assert!(close(curve.set(p), set(at)), "{curve:?} SET {p}");
            assert!(close(curve.get(p), get(at)), "{curve:?} GET {p}");
            assert!(close(curve.get(curve.set(p)), at), "{curve:?} at {p}");
            assert!(close(curve.set(curve.get(p)), at), "{curve:?} at {p}");
        }
        // The track's ends are the span's.
        assert_eq!((curve.set(0.0), curve.set(1.0)), (0.0, 1.0), "{curve:?}");
    }
    // A quarter of the log track is darktable's (10^0.75 − 1) / 999 of the span, its
    // middle (10^1.5 − 1) / 999.
    assert!(close(Curve::Log10.get(0.25), 0.004_628_04));
    assert!(close(Curve::Log10.get(0.5), 0.030_653_43));
}

#[test]
fn curves_are_equal_where_they_place_every_value_alike() {
    assert_eq!(Curve::Log10, Curve::Log10);
    assert_ne!(Curve::Log10, Curve::Linear);
    assert_ne!(LOG2, Curve::Log10);
    // The same functions, wherever they were taken from.
    let again = Curve::Custom {
        set: log2_set,
        get: log2_get,
    };
    assert_eq!(LOG2, again);
    // A tool's own that places values as the linear one does is the linear one.
    let identity = Curve::Custom {
        set: |p| p,
        get: |p| p,
    };
    assert_eq!(identity, Curve::Linear);
}
