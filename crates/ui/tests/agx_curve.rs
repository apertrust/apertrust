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
//! Testing), and a photograph of it in each theme.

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

/// The strip over the range −10 to 6.5 EV, the subject and the ends of the straight part
/// on the curve, `fallback` on the shadows' side where it has lost its S shape there.
fn strip(theme: Builtin, fallback: bool) -> Harness<'static> {
    let samples = s_curve();
    let mut harness = harness()
        .with_size(vec2(320.0, 90.0))
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(theme)))
        .build_ui(move |ui| {
            ui.set_width(296.0);
            let end = |x: f32, fallback| CurveEnd {
                at: [x, s_at(x)],
                fallback,
            };
            let ends = (end(0.45, fallback), end(0.75, false));
            let subject = [0.6, s_at(0.6)];
            AgxCurve::new(NAME, &samples, [-10.0, 6.5], 2.2, subject, ends).show(ui);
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

/// With little to draw, one sample, none, or a range of no width or under a whole EV, it
/// still shows and does not fail.
#[test]
fn a_strip_with_little_to_draw_still_shows() {
    for (samples, range) in [
        (vec![0.5], [-10.0, 6.5]),
        (vec![], [-10.0, 6.5]),
        (s_curve(), [3.0, 3.0]),
        (s_curve(), [-0.4, 0.4]),
    ] {
        let mut harness = harness()
            .with_size(vec2(320.0, 90.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
            .build_ui(move |ui| {
                let end = CurveEnd {
                    at: [0.5, 0.5],
                    fallback: true,
                };
                AgxCurve::new(NAME, &samples, range, 2.2, [0.5, 0.5], (end, end)).show(ui);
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
