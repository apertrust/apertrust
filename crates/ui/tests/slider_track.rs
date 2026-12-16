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

//! A painted track follows the span it shows (`docs/gui.md`, How a widened track looks):
//! a value past the soft range widens the track, and each colour stop sits where its value
//! does on the widened span, the ends holding the colour of the last stop, or, for a ramp
//! set over values, showing the colour of the value there.

use apertrust_ui::Theme;
use apertrust_ui::components::{SliderRow, Track};
use apertrust_ui::testing::harness;
use egui::{Color32, Shape};

const BLACK: Color32 = Color32::BLACK;
const WHITE: Color32 = Color32::WHITE;

fn grey(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

/// The colour stops a row over 0 to 4, its soft range 0 to 1, paints its track with at
/// `value`, as fractions of the track's length.
fn painted(track: &Track, value: f64) -> Vec<(f32, Color32)> {
    let track = track.clone();
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 60.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(move |ui| {
            SliderRow::new("Chroma", value, 0.0..=4.0)
                .soft_range(0.0..=1.0)
                .track(track.clone())
                .show(ui);
        });
    harness.run();
    let mesh = (harness.output().shapes.iter())
        .find_map(|clipped| match &clipped.shape {
            Shape::Mesh(mesh) => Some(mesh.clone()),
            _ => None,
        })
        .expect("a painted track is a mesh");
    // Two vertices a stop, one above the other.
    let xs: Vec<f32> = mesh.vertices.iter().step_by(2).map(|v| v.pos.x).collect();
    let (left, right) = (xs[0], xs[xs.len() - 1]);
    let colours = mesh.vertices.iter().step_by(2).map(|v| v.color);
    xs.iter()
        .map(|x| (x - left) / (right - left))
        .zip(colours)
        .collect()
}

fn near(got: &[(f32, Color32)], want: &[(f32, Color32)]) {
    assert_eq!(got.len(), want.len(), "{got:?} for {want:?}");
    for ((at, colour), (want_at, want_colour)) in got.iter().zip(want) {
        assert!((at - want_at).abs() < 1e-4, "{got:?} for {want:?}");
        assert_eq!(colour, want_colour, "{got:?} for {want:?}");
    }
}

#[test]
fn a_gradient_keeps_its_stops_at_their_values_when_the_track_widens() {
    let gradient = Track::Gradient(vec![(0.0, BLACK), (0.5, grey(100)), (1.0, WHITE)]);
    // At rest, over the soft range: as set.
    near(
        &painted(&gradient, 0.5),
        &[(0.0, BLACK), (0.5, grey(100)), (1.0, WHITE)],
    );
    // Widened to 0 to 4 by a value of 4: the soft range's quarter of the track, white held.
    near(
        &painted(&gradient, 4.0),
        &[
            (0.0, BLACK),
            (0.125, grey(100)),
            (0.25, WHITE),
            (1.0, WHITE),
        ],
    );
}

#[test]
fn a_ramp_shows_the_colour_of_each_value_whatever_span_the_track_shows() {
    // Black at 0 to white at 4, the range, three quarters of the way grey 191.
    let ramp = Track::Ramp {
        domain: (0.0, 4.0),
        stops: vec![(0.0, BLACK), (1.0, WHITE)],
    };
    // At rest the soft range shows its quarter, from black to a quarter grey.
    near(&painted(&ramp, 0.5), &[(0.0, BLACK), (1.0, grey(64))]);
    // Widened to the whole range: the whole ramp, white at the widened end.
    near(&painted(&ramp, 4.0), &[(0.0, BLACK), (1.0, WHITE)]);
    // Widened to 0 to 2: half way along the ramp at the end.
    near(&painted(&ramp, 2.0), &[(0.0, BLACK), (1.0, grey(128))]);
}

#[test]
fn a_ramp_set_over_the_soft_range_holds_its_end_colour_past_it() {
    // Chroma's: white at 0 to a full hue at 1, the soft range's end.
    let hue = Color32::from_rgb(200, 30, 30);
    let ramp = Track::Ramp {
        domain: (0.0, 1.0),
        stops: vec![(0.0, WHITE), (1.0, hue)],
    };
    near(&painted(&ramp, 0.5), &[(0.0, WHITE), (1.0, hue)]);
    // Widened to 4, the hue from a quarter of the way to the end.
    near(
        &painted(&ramp, 4.0),
        &[(0.0, WHITE), (0.25, hue), (1.0, hue)],
    );
}
