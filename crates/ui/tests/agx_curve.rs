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

//! AgX's strip, driven as a screen reader finds it through AccessKit (`docs/gui.md`,
//! Testing), and a photograph of it in each theme, without the photo's light behind the
//! curve and with it.

use apertrust_ui::components::{AgxCurve, CurveEnd};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme};
use egui::vec2;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};

const NAME: &str = "AgX, graph of the tone curve";

/// A curve's output at the input `x`: an S from the foot to the top, as the curve of AgX at
/// its defaults is drawn.
fn s_at(x: f32) -> f32 {
    let logistic = |x: f32| 1.0 / (1.0 + (-9.0 * (x - 0.6)).exp());
    (logistic(x) - logistic(0.0)) / (logistic(1.0) - logistic(0.0))
}

/// The curve sampled at 201 inputs, as the app does.
fn s_curve() -> Vec<f32> {
    (0..=200).map(|k| s_at(k as f32 / 200.0)).collect()
}

/// A photo's light as the curve reads it: most of it either side of the subject, little
/// in the deep shadows, some clipped past the white point into the last bin.
fn light() -> Vec<f32> {
    (0..256)
        .map(|k| {
            let x = (k as f32 + 0.5) / 256.0;
            let bump = |at: f32, width: f32| (-((x - at) / width).powi(2)).exp();
            let clipped = if k == 255 { 0.4 } else { 0.0 };
            bump(0.55, 0.12) + 0.5 * bump(0.75, 0.05) + clipped
        })
        .collect()
}

/// The strip with the subject and the ends of the straight part on the curve, `fallback` on the shadows' side where it has lost its S shape there.
fn strip(theme: Builtin, fallback: bool) -> Harness<'static> {
    strip_over(theme, fallback, None)
}

/// [`strip`], with `histogram` behind the curve where there is one.
fn strip_over(theme: Builtin, fallback: bool, histogram: Option<Vec<f32>>) -> Harness<'static> {
    let samples = s_curve();
    let mut harness = harness()
        .with_size(vec2(320.0, 150.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(theme)))
        .build_ui(move |ui| {
            ui.set_width(296.0);
            let end = |x: f32, fallback| CurveEnd {
                at: [x, s_at(x)],
                fallback,
            };
            let ends = (end(0.45, fallback), end(0.75, false));
            let subject = [0.6, s_at(0.6)];
            let mut curve = AgxCurve::new(NAME, &samples, subject, ends);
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
    let harness = strip(Builtin::Dark, false);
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
                let end = CurveEnd {
                    at: [0.5, 0.5],
                    fallback: true,
                };
                AgxCurve::new(NAME, &samples, [0.5, 0.5], (end, end)).show(ui);
            });
        harness.run();
        assert!(harness.query_by_label(NAME).is_some());
    }
}

/// The strip in the dark and light themes, its shadows' side in the warning colour.
#[test]
fn the_strip_as_the_board_draws_it() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [
        (Builtin::Dark, "agx-curve-dark"),
        (Builtin::Light, "agx-curve-light"),
    ] {
        let mut harness = strip(theme, true);
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
}

/// The strip with the photo's light behind the curve, in the dark and light themes: the
/// histogram filled in the graphs' histogram colour, under the curve and its dots.
#[test]
fn the_strip_draws_the_photo_s_light_behind_the_curve() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [
        (Builtin::Dark, "agx-curve-histogram-dark"),
        (Builtin::Light, "agx-curve-histogram-light"),
    ] {
        let mut harness = strip_over(theme, false, Some(light()));
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
}
