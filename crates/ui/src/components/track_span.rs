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

//! A painted track's colours over the span it shows (`docs/gui.md`, How a widened track
//! looks). A colour band is data, stops at places of some span of values; the track shows
//! another span once a value widens it, and the stops are placed again on that one, as
//! darktable remaps a gradient's stops from the range they were set over onto the visible
//! one (`_draw_baseline`). Where the span shown reaches past the stops' own, the colour of
//! the nearest stop is held; where it covers less, the band is cut and the colours at its
//! ends blended between the stops either side, as cairo blends them.

use egui::Color32;

/// How close to an end of the span a stop is taken to sit on it.
const AT_END: f64 = 1e-6;

/// The stops `stops`, each a fraction of the span `domain` of values, as fractions of the
/// span `(low, high)`: from the colour there at 0 to the colour there at 1, the stops
/// within between. Empty where there are no stops.
pub(super) fn over_span(
    domain: (f64, f64),
    stops: &[(f32, Color32)],
    (low, high): (f64, f64),
) -> Vec<(f32, Color32)> {
    if stops.is_empty() {
        return Vec::new();
    }
    let width = (high - low).max(f64::EPSILON);
    let placed: Vec<(f64, Color32)> = stops
        .iter()
        .map(|&(at, colour)| {
            let value = domain.0 + f64::from(at) * (domain.1 - domain.0);
            ((value - low) / width, colour)
        })
        .collect();
    let colour_at = |place: f64| {
        let after = placed.partition_point(|&(at, _)| at <= place);
        match (after.checked_sub(1).map(|i| placed[i]), placed.get(after)) {
            (Some((a, from)), Some(&(b, to))) if b > a => {
                from.lerp_to_gamma(to, ((place - a) / (b - a)) as f32)
            }
            (Some((_, colour)), _) | (None, Some(&(_, colour))) => colour,
            (None, None) => unreachable!("stops is not empty"),
        }
    };
    let inside = placed
        .iter()
        .filter(|&&(at, _)| at > AT_END && at < 1.0 - AT_END)
        .map(|&(at, colour)| (at as f32, colour));
    std::iter::once((0.0, colour_at(0.0)))
        .chain(inside)
        .chain([(1.0, colour_at(1.0))])
        .collect()
}

#[cfg(test)]
mod tests {
    use egui::Color32;

    use super::over_span;

    const BLACK: Color32 = Color32::BLACK;
    const WHITE: Color32 = Color32::WHITE;

    fn grey(v: u8) -> Color32 {
        Color32::from_rgb(v, v, v)
    }

    /// Black to white over the span 0 to 100, as one ramp's two ends.
    fn ramp() -> Vec<(f32, Color32)> {
        vec![(0.0, BLACK), (1.0, WHITE)]
    }

    #[test]
    fn the_span_the_stops_were_set_over_leaves_them_as_they_are() {
        let stops = vec![(0.0, BLACK), (0.25, grey(40)), (1.0, WHITE)];
        assert_eq!(over_span((0.0, 100.0), &stops, (0.0, 100.0)), stops);
        // However the span's ends round.
        assert_eq!(over_span((-0.3, 0.7), &stops, (-0.3, 0.7)), stops);
    }

    #[test]
    fn a_wider_span_places_the_stops_where_their_values_sit_and_holds_the_ends() {
        // 0 to 100 widened to 0 to 400: white held from a quarter of the way.
        let widened = over_span((0.0, 100.0), &ramp(), (0.0, 400.0));
        assert_eq!(widened, [(0.0, BLACK), (0.25, WHITE), (1.0, WHITE)]);
        // And to the other side too, −100 to 100: black held to the middle.
        let widened = over_span((0.0, 100.0), &ramp(), (-100.0, 100.0));
        assert_eq!(widened, [(0.0, BLACK), (0.5, BLACK), (1.0, WHITE)]);
    }

    #[test]
    fn a_narrower_span_cuts_the_band_and_blends_its_ends() {
        // Black to white over 0 to 100, the span 25 to 75: from a quarter grey to three.
        let cut = over_span((0.0, 100.0), &ramp(), (25.0, 75.0));
        assert_eq!(cut, [(0.0, grey(64)), (1.0, grey(191))]);
    }

    #[test]
    fn a_stop_inside_the_span_stays_between_its_ends() {
        let stops = vec![(0.0, BLACK), (0.5, grey(200)), (1.0, WHITE)];
        let cut = over_span((0.0, 100.0), &stops, (25.0, 100.0));
        assert_eq!(cut.len(), 3);
        assert_eq!(cut[1], (((50.0 - 25.0) / 75.0) as f32, grey(200)));
        assert_eq!(cut[2], (1.0, WHITE));
    }

    #[test]
    fn no_stops_paint_nothing() {
        assert_eq!(over_span((0.0, 1.0), &[], (0.0, 2.0)), []);
    }
}
