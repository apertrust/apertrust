// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

use super::{atof, atoi};

#[test]
fn atof_reads_the_longest_decimal_prefix() {
    let cases: &[(&str, f64)] = &[
        ("1.5", 1.5),
        ("  -2.25e1xyz", -22.5),
        ("\t\n\u{0b}\u{0c}\r7", 7.0),
        ("+3", 3.0),
        (".5", 0.5),
        ("5.", 5.0),
        ("1.2.3", 1.2),
        ("1e", 1.0),
        ("1e+", 1.0),
        ("1E-2", 0.01),
        ("100mm", 100.0),
        ("1.6e0xyz", 1.6),
    ];
    for &(text, value) in cases {
        assert_eq!(atof(text), value, "{text:?}");
    }
}

#[test]
fn atof_is_0_where_no_number_starts() {
    for text in ["", " ", "abc", ".", "-", "+.", "e5", "\u{a0}1"] {
        assert_eq!(atof(text), 0.0, "{text:?}");
    }
}

#[test]
fn atof_reads_hexadecimal_infinity_and_nan() {
    assert_eq!(atof("0x1p-4"), 0.0625);
    assert_eq!(atof("0X1.8"), 1.5);
    assert_eq!(atof("0xA"), 10.0);
    assert_eq!(atof("-0x.8p1"), -1.0);
    assert_eq!(atof("0x1P"), 1.0);
    // No hexadecimal digit after the 0x: C reads the 0 alone.
    assert_eq!(atof("0x"), 0.0);
    assert_eq!(atof("0xg"), 0.0);
    assert_eq!(atof("inf"), f64::INFINITY);
    assert_eq!(atof("-Infinity"), f64::NEG_INFINITY);
    assert!(atof("nan").is_nan());
    assert!(atof("NaN(1)").is_nan());
}

#[test]
fn a_float_field_rounds_the_double_as_c_assigns_it() {
    // Just above the halfway point between 1 and the next float: the nearest double is the
    // halfway point itself, which rounds to even, so C's float is 1, where reading straight
    // into a float rounds up.
    let text = "1.0000000596046448";
    assert_eq!(atof(text) as f32, 1.0);
    assert_ne!(text.parse::<f32>().unwrap(), 1.0);
    assert_eq!(atof("0.1") as f32, 0.1_f32);
}

#[test]
fn atoi_reads_a_sign_and_digits() {
    assert_eq!(atoi("1"), 1);
    assert_eq!(atoi(" 12abc"), 12);
    assert_eq!(atoi("-3"), -3);
    assert_eq!(atoi("+4"), 4);
    assert_eq!(atoi("1.9"), 1);
    assert_eq!(atoi(""), 0);
    assert_eq!(atoi("x1"), 0);
    assert_eq!(atoi("99999999999"), i32::MAX);
    assert_eq!(atoi("-99999999999"), i32::MIN);
}
