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
//! (`toneequal.c`, `gui_post_expose`) and a fixed point's pin, each with the zone read
//! there as its words, which a client draws with the on-photo overlay.

use super::change;
use crate::photo_modes::{Mark, MarkLabel, MarkWords, PlaceRead, Placed, Shape, Style, Tones};
use crate::values::Controls;

/// A place's zone, as its mark's words write it, "−6.3 EV".
pub const MARK_ZONE: &str = "tool-tone_equalizer-mark-zone";
/// A place with nothing read there, darktable's "? EV", a dash.
pub const MARK_NONE: &str = "tool-tone_equalizer-mark-none";

/// A mark for each place of `read`, in its order: the pointer's darktable's exposure
/// cursor, `Tone`, and a fixed point a `Pin`. Each shows the zone read there as it is and
/// after the curve's correction, none while the tool is `None`, off; with nothing read
/// its tones are none and its words a dash. Neither grabs.
pub(super) fn marks(values: Option<&Controls>, read: &[PlaceRead]) -> Vec<Mark> {
    (read.iter())
        .map(|read| {
            let zone = (read.stats)
                .map(|stats| stats.mean)
                .filter(|zone| zone.is_finite());
            let (shape, style) = match read.place {
                Placed::Pointer => (Shape::Pointer, Style::Tone),
                Placed::Point(point) => (Shape::Point(point), Style::Pin),
            };
            let words = match zone {
                None => words(MARK_NONE, &[]),
                Some(zone) => words(MARK_ZONE, &[("zone", zone)]),
            };
            Mark {
                shape,
                style,
                grabs: false,
                label: Some(MarkLabel { lines: vec![words] }),
                tones: zone.map(|zone| tones(values, zone)),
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
