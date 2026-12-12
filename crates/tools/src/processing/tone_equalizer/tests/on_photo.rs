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

//! Adjust on the photo's marks (decision 139): darktable's cursor at the pointer, a pin at
//! a fixed point and a range over a fixed area, each with the zone read there, and a dash
//! with nothing read.

use apertrust_plugin::PlaceStats;

use super::*;
use crate::photo_modes::{MarkLabel, MarkWords, PlaceRead, Placed, Shape, Style, Tones};
use crate::processing::tone_equalizer::on_photo::{MARK_NONE, MARK_RANGE, MARK_ZONE};

fn point(zone: f32) -> PlaceStats {
    PlaceStats {
        mean: zone,
        min: zone,
        max: zone,
    }
}

fn label(id: &str, args: &[(&str, f32)]) -> Option<MarkLabel> {
    Some(MarkLabel {
        lines: vec![MarkWords {
            id: id.to_owned(),
            args: (args.iter())
                .map(|&(name, value)| (name.to_owned(), value))
                .collect(),
        }],
    })
}

fn marks(values: Option<&Controls>, read: &[PlaceRead]) -> Vec<Mark> {
    let image = crate::testing::image();
    ToneEqualizer.marks(ADJUST_ON_THE_PHOTO, values, None, read, &image)
}

/// A fixed point is a pin and the pointer darktable's cursor, each labelled with its zone
/// and showing it as it is and after the curve's correction there, which is none while the
/// tool is off; in the order read, the pointer's last, drawn over the pin.
#[test]
fn a_point_is_a_pin_and_the_pointer_the_cursor_each_with_its_tones() {
    let raised = shown(&[
        (BANDS[2], ControlValue::Number(1.5)),
        (BANDS[6], ControlValue::Number(-0.75)),
    ]);
    let flat = shown(&[]);
    let at = [0.25, 0.75];
    for (case, values) in [
        ("raised", Some(&raised)),
        ("flat", Some(&flat)),
        ("off", None),
    ] {
        for (fixed, pointer) in [(-6.0, -2.0), (-9.0, 1.5), (-4.25, -4.25), (0.0, -1.0)] {
            let read = [
                PlaceRead {
                    place: Placed::Point(at),
                    stats: Some(point(fixed)),
                },
                PlaceRead {
                    place: Placed::Pointer,
                    stats: Some(point(pointer)),
                },
            ];
            let tones = |zone: f32| {
                let change = values.map_or(0.0, |values| change(values, zone).unwrap());
                Some(Tones {
                    before: zone,
                    after: zone + change,
                })
            };
            let mark = |shape, style, zone| Mark {
                shape,
                style,
                grabs: false,
                label: label(MARK_ZONE, &[("zone", zone)]),
                tones: tones(zone),
            };
            assert_eq!(
                marks(values, &read),
                [
                    mark(Shape::Point(at), Style::Pin, fixed),
                    mark(Shape::Pointer, Style::Tone, pointer),
                ],
                "{case} {fixed} {pointer}"
            );
        }
    }
    // The raised bands lift the pin's tone at −6 EV and lower the cursor's at −2 EV.
    let read = [-6.0, -2.0].map(|zone| PlaceRead {
        place: Placed::Pointer,
        stats: Some(point(zone)),
    });
    let changes: Vec<f32> = (marks(Some(&raised), &read).iter())
        .map(|mark| mark.tones.map(|t| t.after - t.before).unwrap())
        .collect();
    assert!(changes[0] > 0.5 && changes[1] < -0.25, "{changes:?}");
}

/// A fixed area is a range round its corners, labelled with its darkest to brightest
/// zones and its average, and shows no tones of its own.
#[test]
fn an_area_is_a_range_of_its_darkest_to_brightest_zones() {
    let corners = [[0.1, 0.2], [0.6, 0.2], [0.6, 0.5], [0.1, 0.5]];
    for (min, mean, max) in [(-7.0, -4.6, -1.5), (-2.0, -2.0, -2.0), (-12.0, -0.5, 2.0)] {
        let read = [PlaceRead {
            place: Placed::Area(corners),
            stats: Some(PlaceStats { mean, min, max }),
        }];
        assert_eq!(
            marks(Some(&shown(&[])), &read),
            [Mark {
                shape: Shape::Outline(corners.to_vec()),
                style: Style::Range,
                grabs: true,
                label: label(
                    MARK_RANGE,
                    &[("darkest", min), ("average", mean), ("brightest", max)]
                ),
                tones: None,
            }],
            "{min} {mean} {max}"
        );
    }
}

/// With nothing read at a place, or a reading that is no number, its mark is still there,
/// its tones none and its words a dash; with no place there is no mark, and the tool's
/// other modes have none.
#[test]
fn a_place_with_no_reading_is_a_dash() {
    let values = shown(&[]);
    let nan = PlaceStats {
        mean: f32::NAN,
        min: -3.0,
        max: -1.0,
    };
    let corners = [[0.1, 0.2], [0.6, 0.2], [0.6, 0.5], [0.1, 0.5]];
    for stats in [None, Some(nan)] {
        let read = [
            (
                Placed::Area(corners),
                Shape::Outline(corners.to_vec()),
                Style::Range,
            ),
            (
                Placed::Point([0.5, 0.5]),
                Shape::Point([0.5, 0.5]),
                Style::Pin,
            ),
            (Placed::Pointer, Shape::Pointer, Style::Tone),
        ];
        for (place, shape, style) in read {
            let dash = Mark {
                shape,
                style,
                grabs: style == Style::Range,
                label: label(MARK_NONE, &[]),
                tones: None,
            };
            let read = [PlaceRead { place, stats }];
            assert_eq!(
                marks(Some(&values), &read),
                std::slice::from_ref(&dash),
                "{stats:?}"
            );
            assert_eq!(marks(None, &read), [dash], "off, {stats:?}");
        }
    }
    assert_eq!(marks(Some(&values), &[]), []);
    let read = [PlaceRead {
        place: Placed::Pointer,
        stats: Some(point(-4.0)),
    }];
    let image = crate::testing::image();
    assert_eq!(
        ToneEqualizer.marks("other", Some(&values), None, &read, &image),
        []
    );
}
