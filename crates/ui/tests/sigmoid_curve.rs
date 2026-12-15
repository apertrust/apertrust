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

//! Sigmoid's strip, driven as a screen reader finds it through AccessKit (`docs/gui.md`,
//! Testing), and a photograph of it in each theme, without the photo's light behind the
//! curve and with it.

use apertrust_ui::components::SigmoidCurve;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme};
use egui::vec2;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};

const NAME: &str = "Dynamic range, graph of the tone curve";

/// Middle grey's input: 8 of the strip's 16 EV from its left, on the cross.
const GREY: f32 = 0.5;

/// A curve's output at the input `x`: rising through middle grey, flattening towards the
/// display's black and white, as Sigmoid's at its defaults is drawn.
fn at(x: f32) -> f32 {
    let film = (1.5 * 16.0 * (x - GREY)).exp2();
    (film / (1.0 + film)).powf(0.42)
}

/// A photo's light as the curve reads it: most of it around middle grey, a little
/// clipped past the strip's right into the last bin.
fn light() -> Vec<f32> {
    (0..256)
        .map(|k| {
            let x = (k as f32 + 0.5) / 256.0;
            let clipped = if k == 255 { 0.3 } else { 0.0 };
            (-((x - 0.5) / 0.1).powi(2)).exp() + clipped
        })
        .collect()
}

/// The strip, with `histogram` behind the curve where there is one.
fn strip(theme: Builtin, histogram: Option<Vec<f32>>) -> Harness<'static> {
    let samples: Vec<f32> = (0..=200).map(|k| at(k as f32 / 200.0)).collect();
    let mut harness = harness()
        .with_size(vec2(320.0, 150.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(theme)))
        .build_ui(move |ui| {
            ui.set_width(296.0);
            let mut curve = SigmoidCurve::new(NAME, &samples);
            if let Some(bins) = &histogram {
                curve = curve.histogram(bins, [0.5 / 256.0, 255.5 / 256.0]);
            }
            curve.show(ui);
        });
    harness.run();
    harness
}

/// It reads as a label of its full name, and it takes no click.
#[test]
fn the_strip_is_a_label_of_its_name() {
    let harness = strip(Builtin::Dark, None);
    let node = harness.get_by_label(NAME);
    assert_eq!(node.accesskit_node().role(), egui::accesskit::Role::Label);
    assert!(
        !node
            .accesskit_node()
            .data()
            .supports_action(egui::accesskit::Action::Click)
    );
}

/// With little to draw, one sample or none, it still shows and does not fail.
#[test]
fn a_strip_with_little_to_draw_still_shows() {
    for samples in [vec![0.5], vec![]] {
        let mut harness = harness()
            .with_size(vec2(320.0, 150.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
            .build_ui(move |ui| {
                SigmoidCurve::new(NAME, &samples).show(ui);
            });
        harness.run();
        assert!(harness.query_by_label(NAME).is_some());
    }
}

/// The strip in the dark and light themes, its centre cross behind the curve, alone and with the photo's
/// light behind the curve.
#[test]
fn the_strip_as_the_board_draws_it() {
    let mut results = SnapshotResults::new();
    for (theme, light_behind, name) in [
        (Builtin::Dark, false, "sigmoid-curve-dark"),
        (Builtin::Light, false, "sigmoid-curve-light"),
        (Builtin::Dark, true, "sigmoid-curve-histogram-dark"),
        (Builtin::Light, true, "sigmoid-curve-histogram-light"),
    ] {
        let mut harness = strip(theme, light_behind.then(light));
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
}
