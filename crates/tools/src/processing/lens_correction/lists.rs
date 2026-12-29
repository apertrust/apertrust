// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/lens.cc)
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

//! The values Lens Correction's three fields offer from their chevrons
//! (`docs/tools/lens-correction.md`, Focal length, Aperture and Distance): darktable
//! 5.8.0's lists for the lens found, as `_lens_set` fills its editable comboboxes
//! (`lens.cc:4362-4551`).
//!
//! - **Focal length** is darktable's table from 4.5 to 2000 mm cut to the lens's range: it
//!   starts at the first value not below the lens's shortest focal length, or at that
//!   focal length itself where it falls between two entries, and ends before the first
//!   value above its longest. darktable's code never adds the longest end, so one between
//!   two entries is not listed; a lens with no longest focal length, or one past 2000 mm,
//!   lists the table to 1600 mm.
//! - **Aperture** is darktable's table from f/0.7 to f/90 from the lens's widest aperture,
//!   or that aperture itself where it falls between two entries.
//! - **Distance** is 0.25 m, each value √2 times the last, to 1000 m, whatever the lens.
//! - **No lens found** lists nothing for any of the three: darktable returns from
//!   `_lens_set` before it fills them.
//!
//! The lens's range comes from the operation as computed values the lists read
//! ([`FieldList::reads`](crate::FieldList::reads)), `None` where no lens is found. The
//! lists give numbers; the app writes them at the fields' digits and with their units.
//! A value of 0 or below, which darktable lists for a lens that records no range, is left
//! out: the fields refuse such a value typed, and a value they refuse is never offered.
//! A value that darktable lists twice, a lens's f-number that is a table's, as its float is
//! a hair under the table's double, is listed once.

use crate::definition::ComputedRead;

use super::LENS;

/// The shortest focal length of the lens found, in mm, which `lens` computes.
const MIN_FOCAL: &str = "lensfun_min_focal";
/// Its longest.
const MAX_FOCAL: &str = "lensfun_max_focal";
/// Its widest aperture, as an f-number: lensfun's `MinAperture`.
const MIN_APERTURE: &str = "lensfun_min_aperture";

/// What the focal length's list is cut to: the lens's range.
pub(super) static FOCAL_READS: [ComputedRead; 2] = [
    ComputedRead {
        id: MIN_FOCAL,
        operation: LENS,
    },
    ComputedRead {
        id: MAX_FOCAL,
        operation: LENS,
    },
];

/// What the aperture's list is cut to: the lens's widest aperture.
pub(super) static APERTURE_READS: [ComputedRead; 1] = [ComputedRead {
    id: MIN_APERTURE,
    operation: LENS,
}];

/// What the distance's list waits for: a lens found, as the shortest focal length says,
/// which a lens found always has.
pub(super) static DISTANCE_READS: [ComputedRead; 1] = [ComputedRead {
    id: MIN_FOCAL,
    operation: LENS,
}];

/// darktable's `focal_values` (`lens.cc:4373-4378`), mm, between its two sentinels, which
/// the cut reads past: `-INFINITY` before the first and `INFINITY` after the last.
const FOCAL_VALUES: [f64; 52] = [
    f64::NEG_INFINITY,
    4.5,
    8.0,
    10.0,
    12.0,
    14.0,
    15.0,
    16.0,
    17.0,
    18.0,
    20.0,
    24.0,
    28.0,
    30.0,
    31.0,
    35.0,
    38.0,
    40.0,
    43.0,
    45.0,
    50.0,
    55.0,
    60.0,
    70.0,
    75.0,
    77.0,
    80.0,
    85.0,
    90.0,
    100.0,
    105.0,
    110.0,
    120.0,
    135.0,
    150.0,
    200.0,
    210.0,
    240.0,
    250.0,
    300.0,
    400.0,
    500.0,
    600.0,
    700.0,
    800.0,
    840.0,
    1000.0,
    1120.0,
    1200.0,
    1600.0,
    2000.0,
    f64::INFINITY,
];

/// darktable's `aperture_values` (`lens.cc:4379-4382`), f-numbers, between its sentinels.
const APERTURE_VALUES: [f64; 41] = [
    f64::NEG_INFINITY,
    0.7,
    0.8,
    0.9,
    1.0,
    1.1,
    1.2,
    1.4,
    1.8,
    2.0,
    2.2,
    2.5,
    2.8,
    3.2,
    3.4,
    4.0,
    4.5,
    5.0,
    5.6,
    6.3,
    7.1,
    8.0,
    9.0,
    10.0,
    11.0,
    13.0,
    14.0,
    16.0,
    18.0,
    20.0,
    22.0,
    25.0,
    29.0,
    32.0,
    38.0,
    45.0,
    50.0,
    54.0,
    64.0,
    90.0,
    f64::INFINITY,
];

/// How many distances darktable lists at most (`lens.cc:4544`): 0.25 m to 1000 m takes all
/// 25.
const DISTANCES: usize = 25;

/// The values of the field of `control` for the lens `read` describes, the ids of its
/// [`FieldList::reads`](crate::FieldList::reads): nothing for a control with no list, and
/// for all three where no lens is found. Only values above 0 are offered.
pub(super) fn field_list(control: &str, read: &[(&str, Option<f32>)]) -> Vec<f32> {
    let get = |id: &str| {
        read.iter()
            .find(|(read, _)| *read == id)
            .and_then(|&(_, value)| value)
    };
    let values = match control {
        "focal_length" => match (get(MIN_FOCAL), get(MAX_FOCAL)) {
            (Some(shortest), Some(longest)) => focal_lengths(shortest, longest),
            _ => Vec::new(),
        },
        "aperture" => get(MIN_APERTURE).map_or_else(Vec::new, apertures),
        "distance" => get(MIN_FOCAL).map_or_else(Vec::new, |_| distances()),
        _ => Vec::new(),
    };
    values.into_iter().filter(|value| *value > 0.0).collect()
}

/// darktable's focal lengths for a lens of `shortest` to `longest` mm (`lens.cc:4440-4466`
/// and 4498-4510), without the lens's current value darktable lists first, which is the
/// field's own. Its quirks stand: the longest end is listed only where it is a table entry,
/// and a lens whose table entries end past 2000 mm lists to 1600 mm.
fn focal_lengths(shortest: f32, longest: f32) -> Vec<f32> {
    let (shortest, longest) = (f64::from(shortest), f64::from(longest));
    let mut values = FOCAL_VALUES;
    let last = values.len() - 1;
    // The first entry not below the shortest, and the first above the longest, by position.
    let mut first = 1;
    let mut end = None;
    for (at, &value) in values.iter().enumerate().take(last).skip(1) {
        if value < shortest {
            first = at + 1;
        }
        if value > longest && end.is_none() {
            end = Some(at);
        }
    }
    // A shortest focal length between two entries takes the place of the one before.
    if values[first] > shortest {
        values[first - 1] = shortest;
        first -= 1;
    }
    // No longest end, or one past the table, ends at 2000 mm, which is not listed.
    let mut end = match end {
        Some(end) if longest != 0.0 => end,
        _ => last - 1,
    };
    if end < first {
        end = first + 1;
    }
    narrowed(values.get(first..end))
}

/// darktable's apertures from the lens's widest, `widest` (`lens.cc:4469-4486`), without the
/// current value listed first.
fn apertures(widest: f32) -> Vec<f32> {
    let widest = f64::from(widest);
    let mut values = APERTURE_VALUES;
    let end = values.len() - 1;
    let mut first = 1;
    for (at, &value) in values.iter().enumerate().take(end).skip(1) {
        if value < widest {
            first = at + 1;
        }
    }
    if values[first] > widest {
        values[first - 1] = widest;
        first -= 1;
    }
    narrowed(values.get(first..end))
}

/// darktable's distances (`lens.cc:4536-4551`): 0.25 m, each √2 times the last in single
/// precision, the last held at 1000 m.
fn distances() -> Vec<f32> {
    let mut distance = 0.25_f32;
    let mut listed = Vec::new();
    for _ in 0..DISTANCES {
        distance = distance.min(1000.0);
        listed.push(distance);
        if distance >= 1000.0 {
            break;
        }
        distance *= std::f32::consts::SQRT_2;
    }
    listed
}

/// `values` as the list's numbers, each once: darktable compares the lens's floats with its
/// table's doubles, so a value the table has, 2.8 as a float being a hair under 2.8 as a
/// double, it lists twice, written alike.
fn narrowed(values: Option<&[f64]>) -> Vec<f32> {
    let mut listed: Vec<f32> = Vec::new();
    for &value in values.unwrap_or_default() {
        let value = value as f32;
        if listed.last() != Some(&value) {
            listed.push(value);
        }
    }
    listed
}

#[cfg(test)]
mod tests;
