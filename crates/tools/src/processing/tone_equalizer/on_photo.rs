// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2018-2026  darktable developers (ported from src/iop/toneequal.c)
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

//! Adjust on the photo's marks (decision 139): darktable's exposure cursor at the pointer
//! (`toneequal.c`, `gui_post_expose`), a fixed point's pin and a fixed area's range, each
//! with the zone read there as its words, which a client draws with the on-photo overlay.

use super::change;
use crate::photo_modes::{Mark, MarkLabel, MarkWords, PlaceRead, Placed, Shape, Style, Tones};
use crate::values::Controls;

/// A place's zone, as its mark's words write it, "−6.3 EV".
pub const MARK_ZONE: &str = "tool-tone_equalizer-mark-zone";
/// A place with nothing read there, darktable's "? EV", a dash.
pub const MARK_NONE: &str = "tool-tone_equalizer-mark-none";
/// An area's darkest to brightest zones, with its average, "−1.8 to −0.4 EV".
pub const MARK_RANGE: &str = "tool-tone_equalizer-mark-range";

/// A mark for each place of `read`, in its order: the pointer's darktable's exposure
/// cursor, `Tone`; a fixed point a `Pin`; a fixed area a `Range` round its corners. The
/// cursor and the pin show the zone read there as it is and after the curve's correction,
/// none while the tool is `None`, off; with nothing read their tones are none and their
/// words a dash. A range grabs, a press inside it moving it; the rest do not.
pub(super) fn marks(values: Option<&Controls>, read: &[PlaceRead]) -> Vec<Mark> {
    (read.iter())
        .map(|read| {
            let stats = read.stats.filter(|stats| {
                [stats.min, stats.mean, stats.max]
                    .iter()
                    .all(|v| v.is_finite())
            });
            let (shape, style) = match read.place {
                Placed::Pointer => (Shape::Pointer, Style::Tone),
                Placed::Point(point) => (Shape::Point(point), Style::Pin),
                Placed::Area(corners) => (Shape::Outline(corners.to_vec()), Style::Range),
            };
            let tones = (style != Style::Range)
                .then_some(stats)
                .flatten()
                .map(|stats| tones(values, stats.mean));
            let words = match (stats, style) {
                (None, _) => words(MARK_NONE, &[]),
                (Some(stats), Style::Range) => words(
                    MARK_RANGE,
                    &[
                        ("darkest", stats.min),
                        ("average", stats.mean),
                        ("brightest", stats.max),
                    ],
                ),
                (Some(stats), _) => words(MARK_ZONE, &[("zone", stats.mean)]),
            };
            Mark {
                shape,
                style,
                grabs: style == Style::Range,
                label: Some(MarkLabel { lines: vec![words] }),
                tones,
            }
        })
        .collect()
}

/// The zone `zone` as it is, and after the correction the curve through the bands makes
/// there, none while the tool is `None`, off, or where no curve fits them.
fn tones(values: Option<&Controls>, zone: f32) -> Tones {
    let change = values
        .and_then(|values| change(values, zone))
        .unwrap_or(0.0);
    Tones {
        before: zone,
        after: zone + change,
    }
}

fn words(id: &str, args: &[(&str, f32)]) -> MarkWords {
    MarkWords {
        id: id.to_owned(),
        args: (args.iter())
            .map(|&(name, value)| (name.to_owned(), value))
            .collect(),
    }
}
