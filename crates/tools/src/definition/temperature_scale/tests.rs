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

use apertrust_base::settings::Choice;

use super::{RANGE, TemperatureScale};

/// White Balance's track at rest: the whole range.
const TRACK: (f64, f64) = RANGE;

/// The issue's table: each scale's place, in percent of the track, for 3200, 5000, 6500 and
/// 10000 K. Logarithmic's 10000 K is 64.4 %, which the table rounds to 65: the rule, each 1 %
/// multiplying the temperature by one factor, holds it at 64.
const TABLE: [(TemperatureScale, [f64; 4]); 3] = [
    (TemperatureScale::TwoPart, [13.0, 30.0, 45.0, 64.0]),
    (TemperatureScale::Logarithmic, [20.0, 38.0, 48.0, 64.0]),
    (TemperatureScale::Even, [6.0, 13.0, 20.0, 35.0]),
];
const KELVINS: [f64; 4] = [3200.0, 5000.0, 6500.0, 10000.0];

/// A temperature the slider writes: whole kelvin, as its row shows none after the point.
fn read_back(scale: TemperatureScale, kelvin: f64, span: (f64, f64)) -> f64 {
    let (set, get) = scale.curve();
    let position = ((kelvin - span.0) / (span.1 - span.0)) as f32;
    let place = set(position, span);
    let position = get(place, span);
    (span.0 + f64::from(position) * (span.1 - span.0)).round()
}

#[test]
fn the_ends_of_the_range_are_the_ends_of_the_track_under_each_scale() {
    for scale in TemperatureScale::ALL {
        assert_eq!(scale.place(RANGE.0, TRACK), 0.0, "{scale:?}");
        assert!(
            (scale.place(RANGE.1, TRACK) - 1.0).abs() < 1e-12,
            "{scale:?}"
        );
        let (set, get) = scale.curve();
        assert_eq!((set(0.0, TRACK), set(1.0, TRACK)), (0.0, 1.0), "{scale:?}");
        assert!((get(0.0, TRACK)).abs() < 1e-6, "{scale:?}");
        assert!((get(1.0, TRACK) - 1.0).abs() < 1e-6, "{scale:?}");
    }
}

#[test]
fn seven_thousand_kelvin_is_the_middle_of_the_track_under_two_part_alone() {
    let at = |scale: TemperatureScale| scale.place(7000.0, TRACK);
    assert!((at(TemperatureScale::TwoPart) - 0.5).abs() < 1e-12);
    // Even's 7000 K is 22 % in, Logarithmic's 51 %.
    assert!((at(TemperatureScale::Even) - 5099.0 / 23099.0).abs() < 1e-12);
    assert!((at(TemperatureScale::Logarithmic) - 0.506).abs() < 1e-3);
}

#[test]
fn each_scale_places_everyday_light_where_the_issue_s_table_says() {
    for (scale, percents) in TABLE {
        for (kelvin, percent) in KELVINS.into_iter().zip(percents) {
            let place = scale.place(kelvin, TRACK) * 100.0;
            assert_eq!(
                place.round(),
                percent,
                "{scale:?} at {kelvin} K is {place} %"
            );
        }
    }
}

#[test]
fn each_position_reads_back_the_temperature_put_in() {
    // Every whole kelvin of White Balance's range under every scale, and Colour Calibration's
    // track at rest and widened to its hard range.
    let tracks = [TRACK, (3000.0, 7000.0), (1667.0, 25000.0), (1667.0, 7000.0)];
    for scale in TemperatureScale::ALL {
        for span in tracks {
            let (first, last) = (span.0.ceil() as u32, span.1.floor() as u32);
            for kelvin in (first..=last).step_by(7).map(f64::from) {
                assert_eq!(
                    read_back(scale, kelvin, span),
                    kelvin,
                    "{scale:?} over {span:?}"
                );
            }
            for kelvin in KELVINS
                .into_iter()
                .filter(|k| (span.0..=span.1).contains(k))
            {
                assert_eq!(
                    read_back(scale, kelvin, span),
                    kelvin,
                    "{scale:?} over {span:?}"
                );
            }
            // And a place read as a value and placed again is the place.
            for place in (0..=100).map(|i| f64::from(i) / 100.0) {
                let kelvin = scale.kelvin(place, span);
                assert!(
                    (scale.place(kelvin, span) - place).abs() < 1e-9,
                    "{scale:?} {place}"
                );
            }
        }
    }
}

#[test]
fn a_scale_only_moves_a_value_along_the_track_never_off_it() {
    // Each place rises with the temperature, so a drag never doubles back.
    for scale in TemperatureScale::ALL {
        let places: Vec<f64> = (1901..=25000)
            .step_by(13)
            .map(|k| scale.place(f64::from(k), TRACK))
            .collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{scale:?}");
    }
}

#[test]
fn logarithmic_multiplies_the_temperature_by_one_factor_for_each_percent() {
    let scale = TemperatureScale::Logarithmic;
    let factor = (RANGE.1 / RANGE.0).powf(0.01);
    for percent in 0..99 {
        let now = scale.kelvin(f64::from(percent) / 100.0, TRACK);
        let next = scale.kelvin(f64::from(percent + 1) / 100.0, TRACK);
        assert!((next / now - factor).abs() < 1e-9, "{percent} %");
    }
}

#[test]
fn even_is_darktable_s_track_and_two_part_is_even_below_the_join() {
    for kelvin in [1901.0, 2500.0, 4000.0, 7000.0, 12000.0, 25000.0] {
        let even = TemperatureScale::Even.place(kelvin, TRACK);
        assert!((even - (kelvin - 1901.0) / 23099.0).abs() < 1e-12);
    }
    // Over the left half, one kelvin moves the track as far at 2000 K as at 6900 K.
    let step = |kelvin: f64| {
        let two = TemperatureScale::TwoPart;
        two.place(kelvin + 1.0, TRACK) - two.place(kelvin, TRACK)
    };
    assert!((step(2000.0) - step(6900.0)).abs() < 1e-12);
}

#[test]
fn a_track_over_part_of_the_range_stretches_that_part_of_the_scale() {
    // Colour Calibration's track at rest, 3000 to 7000 K, is the scale's own part of it.
    let span = (3000.0, 7000.0);
    for scale in TemperatureScale::ALL {
        assert!(scale.place(3000.0, span).abs() < 1e-12);
        assert!((scale.place(7000.0, span) - 1.0).abs() < 1e-12);
    }
    // Even and Two-part are the same even track there, Logarithmic leans to the warm end.
    let middle = |scale: TemperatureScale| scale.place(5000.0, span);
    assert!((middle(TemperatureScale::Even) - 0.5).abs() < 1e-12);
    assert!((middle(TemperatureScale::TwoPart) - 0.5).abs() < 1e-12);
    assert!(middle(TemperatureScale::Logarithmic) > 0.5);
}

#[test]
fn the_scales_are_named_by_their_ids_and_two_part_is_the_default() {
    for (scale, id) in TemperatureScale::ALL.into_iter().zip(TemperatureScale::IDS) {
        assert_eq!(scale.id(), id);
        assert_eq!(TemperatureScale::from_id(id), Some(scale));
    }
    assert_eq!(TemperatureScale::default(), TemperatureScale::TwoPart);
}
