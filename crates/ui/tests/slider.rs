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

//! A slider on darktable's curves (`docs/gui.md`, How the rows are laid out): a click, a
//! drag and a key on a log track, its fill and its marker where the curve puts the value,
//! and the gallery's rows photographed in the dark and the light theme, accepted with
//! `UPDATE_SNAPSHOTS=1 cargo test -p apertrust-ui --test slider`, reviewed like a golden
//! image.

mod common;

use apertrust_ui::components::{Marker, SliderAction, SliderCurve, SliderRow, set_marker};
use apertrust_ui::gallery::Gallery;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme};
use egui::accesskit::Role;
use egui::{Key, Pos2, Rangef, Shape, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

/// A slider from 0 to `top` on darktable's log curve, `decimals` shown, a step of 1, the
/// circle its marker, holding what it last set.
fn log_slider(top: f64, value: f64, decimals: usize) -> Harness<'static, f64> {
    harness()
        .with_size(egui::vec2(320.0, 60.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            set_marker(ctx, Marker::Circle);
        })
        .build_ui_state(
            move |ui, value: &mut f64| {
                let action = SliderRow::new("Focal length", *value, 0.0..=top)
                    .step(1.0)
                    .decimals(decimals)
                    .curve(SliderCurve::Log10)
                    .show(ui);
                if let Some(SliderAction::Set { value: set, .. }) = action {
                    *value = set;
                }
            },
            value,
        )
}

/// Where the marker's centre runs along the slider's track.
fn travel(harness: &Harness<'_, f64>) -> Rangef {
    let track = harness
        .get_by_role_and_label(Role::Slider, "Focal length")
        .rect();
    Marker::Circle.travel(track.x_range(), &apertrust_ui::theme(&harness.ctx).sizes)
}

/// The point `place` of the way along the marker's travel, on the track.
fn at(harness: &Harness<'_, f64>, place: f32) -> Pos2 {
    let track = harness
        .get_by_role_and_label(Role::Slider, "Focal length")
        .rect();
    let travel = travel(harness);
    pos2(travel.min + place * travel.span(), track.center().y)
}

/// darktable's value at `place` along a log track from 0 to `top`: `_curve_log10`'s GET,
/// `(10^(3 · place) − 1) / 999` of the span.
fn darktable_s(top: f64, place: f64) -> f64 {
    top * (10f64.powf(3.0 * place) - 1.0) / 999.0
}

#[test]
fn a_click_at_a_quarter_of_a_log_track_sets_darktable_s_value_for_it() {
    let mut harness = log_slider(1000.0, 0.0, 3);
    harness.run();
    let quarter = at(&harness, 0.25);
    harness.drag_at(quarter);
    harness.run();
    harness.drop_at(quarter);
    harness.run();
    // 4.628, rounded to the decimals shown; a linear track's quarter would be 250.
    let value = *harness.state();
    assert!((value - darktable_s(1000.0, 0.25)).abs() < 6e-4, "{value}");
}

#[test]
fn a_drag_on_a_log_track_follows_the_curve() {
    let mut harness = log_slider(1000.0, 0.0, 3);
    harness.run();
    harness.drag_at(at(&harness, 0.25));
    harness.run();
    for place in [0.5, 0.75, 1.0 / 3.0] {
        harness.hover_at(at(&harness, place));
        harness.run();
        let value = *harness.state();
        let expected = darktable_s(1000.0, f64::from(place));
        assert!(
            (value - expected).abs() < 1e-3 * expected.max(1.0),
            "{value} at {place}"
        );
    }
    harness.drop_at(at(&harness, 1.0 / 3.0));
    harness.run();
    // A third of the way is the span's first hundredth, less 0.9 of a thousandth.
    assert!(
        (*harness.state() - 9.009).abs() < 2e-3,
        "{}",
        harness.state()
    );
}

#[test]
fn the_fill_and_the_marker_sit_where_the_curve_puts_the_value() {
    for value in [1.0, 10.0, 100.0, 1000.0] {
        let mut harness = log_slider(1000.0, value, 3);
        harness.run();
        let travel = travel(&harness);
        // darktable's `_curve_log10` SET: 100 of 1000 two thirds of the way along, where a
        // linear track puts it a tenth of the way.
        let place = ((value * 999.0 / 1000.0 + 1.0).log10() / 3.0) as f32;
        let x = travel.min + place * travel.span();
        let fill = Theme::default().colors.slider_fill;
        let shapes = &harness.output().shapes;
        let fills: Vec<f32> = (shapes.iter())
            .filter_map(|clipped| match &clipped.shape {
                Shape::Rect(rect) if rect.fill == fill => Some(rect.rect.right()),
                _ => None,
            })
            .collect();
        let markers: Vec<f32> = (shapes.iter())
            .filter_map(|clipped| match &clipped.shape {
                Shape::Circle(circle) => Some(circle.center.x),
                _ => None,
            })
            .collect();
        assert_eq!(fills.len(), 1, "{fills:?}");
        assert_eq!(markers.len(), 1, "{markers:?}");
        assert!(
            (fills[0] - x).abs() < 0.01,
            "{value}: fill to {}, not {x}",
            fills[0]
        );
        assert!(
            (markers[0] - x).abs() < 0.01,
            "{value}: marker at {}, not {x}",
            markers[0]
        );
    }
}

#[test]
fn a_key_steps_a_log_slider_by_darktable_s_ratio_of_its_value() {
    // darktable's `_slider_add_step`: `value · (0.97^(−1) − 1)`, about 3.1%, never less
    // than the last decimal shown, then rounded to the decimals by `_slider_set_normalized`,
    // the second step from the rounded value: Focal length's whole millimetres. A linear
    // track's step of 1 would give 101 and 102 from 100.
    for (from, steps) in [
        (10.0, [11.0, 12.0]),
        (100.0, [103.0, 106.0]),
        (1000.0, [1031.0, 1063.0]),
    ] {
        let mut harness = log_slider(2000.0, from, 0);
        harness.run();
        harness
            .get_by_role_and_label(Role::Slider, "Focal length")
            .focus();
        harness.run();
        for darktable in steps {
            harness.key_press(Key::ArrowRight);
            harness.run();
            assert_eq!(*harness.state(), darktable, "from {from}");
        }
    }
}

/// The gallery's slider curves, Focal length's log and Aspect adjust's own, in the dark
/// and the light theme.
#[test]
fn the_slider_curves_in_the_dark_and_the_light_theme() {
    let size = egui::vec2(330.0, 150.0);
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "slider-curves-dark"),
        (Builtin::Light, "slider-curves-light"),
    ] {
        results.extend(common::photograph_section(
            which,
            size,
            name,
            Gallery::show_slider_curves,
        ));
    }
}

/// The painted tracks White balance's rows use, Temperature's from blue to amber and Tint's
/// from green to magenta, enabled and disabled, in the dark and the light theme.
#[test]
fn the_painted_tracks_in_the_dark_and_the_light_theme() {
    let size = egui::vec2(330.0, 260.0);
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "slider-tracks-dark"),
        (Builtin::Light, "slider-tracks-light"),
    ] {
        results.extend(common::photograph_section(
            which,
            size,
            name,
            Gallery::show_slider_tracks,
        ));
    }
}
