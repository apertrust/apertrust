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

//! The lists of Focal length, Aperture and Distance against what darktable 5.8.0's
//! `_lens_set` lists (`lens.cc:4362-4551`), worked out from its code by hand for each lens:
//! a zoom, a prime, ends between two entries, ranges past the table, a lens with no range
//! and no lens at all.

use super::*;

/// The lens `shortest` to `longest` mm, widest at f/`widest`, as `lens` computes it.
fn lens(shortest: f32, longest: f32, widest: f32) -> [(&'static str, Option<f32>); 3] {
    [
        (MIN_FOCAL, Some(shortest)),
        (MAX_FOCAL, Some(longest)),
        (MIN_APERTURE, Some(widest)),
    ]
}

/// No lens found: nothing computed.
const NONE: [(&str, Option<f32>); 3] = [(MIN_FOCAL, None), (MAX_FOCAL, None), (MIN_APERTURE, None)];

#[test]
fn a_zoom_s_focal_lengths_run_from_its_shortest_to_its_longest_end_in_the_table() {
    let none: [f32; 0] = [];
    for (shortest, longest, listed) in [
        // Both ends are entries of the table.
        (
            18.0,
            55.0,
            &[
                18.0, 20.0, 24.0, 28.0, 30.0, 31.0, 35.0, 38.0, 40.0, 43.0, 45.0, 50.0, 55.0,
            ][..],
        ),
        (
            70.0,
            300.0,
            &[
                70.0, 75.0, 77.0, 80.0, 85.0, 90.0, 100.0, 105.0, 110.0, 120.0, 135.0, 150.0,
                200.0, 210.0, 240.0, 250.0, 300.0,
            ],
        ),
        (4.5, 10.0, &[4.5, 8.0, 10.0]),
        // The shortest end between two entries takes the place of the entry below it, and
        // is listed first; the longest between two is not listed, as darktable's code
        // never adds it, and the list ends at the entry before the first above it.
        (
            10.5,
            22.0,
            &[10.5, 12.0, 14.0, 15.0, 16.0, 17.0, 18.0, 20.0],
        ),
        (17.5, 24.0, &[17.5, 18.0, 20.0, 24.0]),
        // Under the table's first entry: the shortest is listed in its own place.
        (3.0, 8.0, &[3.0, 4.5, 8.0]),
        // Past the table: no entry above the longest, so the list ends before 2000 mm.
        (
            600.0,
            4000.0,
            &[600.0, 700.0, 800.0, 840.0, 1000.0, 1120.0, 1200.0, 1600.0],
        ),
        // The table's last entries are never listed, so a lens of 2000 mm or more has none.
        (3000.0, 3000.0, &none),
        // A longest end of 0, that the lens has none, runs on to 1600 mm.
        (
            600.0,
            0.0,
            &[600.0, 700.0, 800.0, 840.0, 1000.0, 1120.0, 1200.0, 1600.0],
        ),
        // The ends the wrong way round list the shortest alone.
        (100.0, 50.0, &[100.0]),
        (2000.0, 2000.0, &none),
    ] {
        let found = lens(shortest, longest, 2.8);
        assert_eq!(
            field_list("focal_length", &found),
            listed,
            "{shortest} to {longest}"
        );
    }
}

#[test]
fn a_prime_s_focal_length_is_listed_alone_whether_or_not_the_table_has_it() {
    for focal in [8.0, 35.0, 50.0, 85.0, 135.0, 52.0, 6.0, 23.0, 1300.0] {
        let found = lens(focal, focal, 1.8);
        assert_eq!(field_list("focal_length", &found), [focal], "{focal}");
    }
}

#[test]
fn a_lens_with_no_range_lists_the_whole_table_from_4_5_to_1600_but_never_0() {
    // darktable lists the shortest, 0, first; a field refuses it, so it is not offered.
    let table = field_list("focal_length", &lens(0.0, 0.0, 2.8));
    assert_eq!(table.first(), Some(&4.5));
    assert_eq!(table.last(), Some(&1600.0));
    assert_eq!(table.len(), 49);
    assert!(table.iter().all(|focal| *focal > 0.0));
    assert!(table.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn the_apertures_run_from_the_widest_the_lens_opens_to_f_90() {
    // The widest, how the list starts, how many it holds and what it ends on.
    for (widest, head, count, last) in [
        (2.8, &[2.8, 3.2, 3.4][..], 28, 90.0),
        // An entry of the table: listed first, nothing wider before it.
        (1.4, &[1.4, 1.8, 2.0, 2.2, 2.5, 2.8][..], 33, 90.0),
        // Between two entries: the widest takes the place of the one below it.
        (2.4, &[2.4, 2.5, 2.8][..], 30, 90.0),
        // Wider than the table's first entry, which then follows it.
        (0.5, &[0.5, 0.7, 0.8][..], 40, 90.0),
        // The table's last entry, and past it: listed alone.
        (90.0, &[90.0][..], 1, 90.0),
        (100.0, &[100.0][..], 1, 100.0),
        // A lens that records none lists the table from f/0.7, never 0.
        (0.0, &[0.7, 0.8, 0.9][..], 39, 90.0),
    ] {
        let listed = field_list("aperture", &lens(50.0, 50.0, widest));
        assert_eq!(&listed[..head.len()], head, "f/{widest}");
        assert_eq!(listed.len(), count, "f/{widest}");
        assert_eq!(listed.last(), Some(&last), "f/{widest}");
        assert!(
            listed.windows(2).all(|pair| pair[0] < pair[1]),
            "f/{widest}"
        );
    }
}

/// darktable compares a lens's float with its table's doubles, so an f-number the table has,
/// 2.8 as a float being a hair under 2.8 as a double, it lists twice, "2.8" and "2.8". The
/// list holds each value once.
#[test]
fn an_aperture_the_table_has_is_listed_once() {
    for widest in [1.4, 2.8, 5.6, 1.8, 4.0] {
        let listed = field_list("aperture", &lens(50.0, 50.0, widest));
        assert_eq!(listed[0], widest);
        assert_ne!(listed[1], widest, "f/{widest}");
    }
}

#[test]
fn the_distances_are_25_values_from_a_quarter_of_a_metre_each_root_2_times_the_last() {
    let distances = field_list("distance", &lens(50.0, 50.0, 1.8));
    assert_eq!(distances.len(), 25);
    assert_eq!(distances.first(), Some(&0.25));
    assert_eq!(distances.last(), Some(&1000.0));
    for (at, distance) in distances.iter().enumerate().take(24) {
        let exact = 0.25 * 2.0_f64.powf(at as f64 / 2.0);
        assert!(
            (f64::from(*distance) / exact - 1.0).abs() < 1e-5,
            "{at}: {distance} against {exact}"
        );
    }
    // Every second one is a doubling: 0.25, 0.5, 1, 2, 4, ..., 512.
    let doubled: Vec<f32> = distances.iter().copied().step_by(2).take(12).collect();
    for (value, exact) in doubled
        .iter()
        .zip((0..12).map(|k| 0.25 * f64::from(1 << k)))
    {
        assert!(
            (f64::from(*value) / exact - 1.0).abs() < 1e-5,
            "{value} {exact}"
        );
    }
    // The last is the first past 1000 m, held there: 724.08 × √2 is 1024.
    assert!(distances[23] < 1000.0 && distances[23] > 700.0);
    // Whatever the lens: the list does not follow its range.
    assert_eq!(distances, field_list("distance", &lens(8.0, 800.0, 8.0)));
}

#[test]
fn no_lens_found_lists_nothing_for_any_of_the_three() {
    for control in ["focal_length", "aperture", "distance"] {
        assert_eq!(field_list(control, &NONE), Vec::<f32>::new(), "{control}");
        assert_eq!(field_list(control, &[]), Vec::<f32>::new(), "{control}");
    }
    // A lens whose shortest end is known but whose longest is not has no focal list.
    let half = [(MIN_FOCAL, Some(18.0)), (MAX_FOCAL, None)];
    assert_eq!(field_list("focal_length", &half), Vec::<f32>::new());
}

#[test]
fn a_control_with_no_list_lists_nothing() {
    assert_eq!(
        field_list("scale", &lens(18.0, 55.0, 2.8)),
        Vec::<f32>::new()
    );
    assert_eq!(field_list("", &lens(18.0, 55.0, 2.8)), Vec::<f32>::new());
}

/// The lists read the operation's ids, and the focal length's two ends, the aperture's one
/// and the distance's, which waits for a lens, are what a field's definition names.
#[test]
fn the_reads_name_what_the_operation_computes_for_the_lens_found() {
    let ids = |reads: &[ComputedRead]| reads.iter().map(|read| read.id).collect::<Vec<_>>();
    assert_eq!(
        ids(&FOCAL_READS),
        ["lensfun_min_focal", "lensfun_max_focal"]
    );
    assert_eq!(ids(&APERTURE_READS), ["lensfun_min_aperture"]);
    assert_eq!(ids(&DISTANCE_READS), ["lensfun_min_focal"]);
    for read in FOCAL_READS
        .iter()
        .chain(&APERTURE_READS)
        .chain(&DISTANCE_READS)
    {
        assert_eq!(read.operation, "lens");
    }
}
