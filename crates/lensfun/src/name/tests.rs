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
use super::{NameNumbers, parse_lens_name};

fn numbers(
    min_focal: Option<f32>,
    max_focal: Option<f32>,
    min_aperture: Option<f32>,
) -> Option<NameNumbers> {
    Some(NameNumbers {
        min_focal,
        max_focal,
        min_aperture,
    })
}

#[test]
fn the_first_pattern_reads_focal_range_then_aperture() {
    let cases = [
        (
            "Canon EF 100mm f/2.8 Macro USM",
            numbers(Some(100.0), None, Some(2.8)),
        ),
        (
            "Canon EF-S 18-55mm f/3.5-5.6 IS",
            numbers(Some(18.0), Some(55.0), Some(3.5)),
        ),
        ("EF  100mm  F2.8", numbers(Some(100.0), None, Some(2.8))),
        ("50mm f1.8", numbers(Some(50.0), None, Some(1.8))),
        ("50 f/1.8", numbers(Some(50.0), None, Some(1.8))),
        ("28-75 f/2.8", numbers(Some(28.0), Some(75.0), Some(2.8))),
        ("MM 50MM F/2", numbers(Some(50.0), None, Some(2.0))),
        ("Lens\t24mm\tf/1.4", numbers(Some(24.0), None, Some(1.4))),
        // `1/` and `1:` are taken where a number follows them, the longer match.
        ("35mm 1/2", numbers(Some(35.0), None, Some(2.0))),
        ("Foo 10mm 1:4", numbers(Some(10.0), None, Some(4.0))),
        // Without one, the 1 itself is the aperture.
        ("35mm 1:", numbers(Some(35.0), None, Some(1.0))),
        // A run of digits and points is read as far as atof reads it.
        ("a 12-.5mm f/2", None),
        ("12mm 1.8-", numbers(Some(12.0), None, Some(1.8))),
    ];
    for (name, expected) in cases {
        assert_eq!(parse_lens_name(name), expected, "{name:?}");
    }
}

#[test]
fn the_second_pattern_reads_a_ratio_then_the_focal_range() {
    let cases = [
        (
            "smc PENTAX-DA 1:2.8 40mm Limited",
            numbers(Some(40.0), None, Some(2.8)),
        ),
        (
            "A 1:2.8-4 12-24 mm",
            numbers(Some(12.0), Some(24.0), Some(2.8)),
        ),
        (
            "m 1:2-3 50-100",
            numbers(Some(50.0), Some(100.0), Some(2.0)),
        ),
    ];
    for (name, expected) in cases {
        assert_eq!(parse_lens_name(name), expected, "{name:?}");
    }
}

#[test]
fn the_third_pattern_reads_aperture_over_focal_length() {
    let cases = [
        (
            "Carl Zeiss Distagon T* 2.8/21 ZE",
            numbers(Some(21.0), None, Some(2.8)),
        ),
        ("17-40/4", numbers(Some(4.0), None, Some(17.0))),
        ("1.4/ 50", numbers(Some(50.0), None, Some(1.4))),
        ("2-4/ 3-5", numbers(Some(3.0), Some(5.0), Some(2.0))),
        ("x2.8/12-24mm", numbers(Some(12.0), Some(24.0), Some(2.8))),
    ];
    for (name, expected) in cases {
        assert_eq!(parse_lens_name(name), expected, "{name:?}");
    }
}

#[test]
fn a_name_with_no_pattern_gives_nothing() {
    for name in [
        "",
        "Zoom 70-200mm",
        "Adapter 2x",
        "18-55mm f/",
        "foo 50-mm f/2",
        "2-/3",
        "Objectif",
    ] {
        assert_eq!(parse_lens_name(name), None, "{name:?}");
    }
}
