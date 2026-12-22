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

use apertrust_ui::components::{
    Marker, SliderAction, SliderCurve, SliderRow, Wheel, set_marker, set_wheel_scrolls_panel,
};
use apertrust_ui::gallery::Gallery;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme};
use egui::accesskit::{Action, ActionRequest, Role};
use egui::os::OperatingSystem;
use egui::{Key, Pos2, Rangef, Shape, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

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

#[test]
fn a_key_steps_a_temperature_by_1_mired() {
    // darktable master's `_slider_reciprocal_delta` with `dt_bauhaus_slider_set_step_reciprocal
    // (…, 1e-6f)`: `1 / value` moves by 1e-6 a step, 10 with Shift, then the value is rounded
    // to the slider's whole kelvin, the next step from the rounded value. A step of 1 K would
    // give 5001 from 5000.
    for (from, key, shift, steps) in [
        (5000.0, Key::ArrowRight, false, [5025.0, 5050.0]),
        (5000.0, Key::ArrowLeft, false, [4975.0, 4950.0]),
        (2000.0, Key::ArrowRight, false, [2004.0, 2008.0]),
        (10000.0, Key::ArrowRight, false, [10101.0, 10204.0]),
        (5000.0, Key::ArrowRight, true, [5263.0, 5555.0]),
        // Past 25000 K it lands on the range's end, as darktable's clamp does.
        (24900.0, Key::ArrowRight, false, [25000.0, 25000.0]),
    ] {
        let mut harness = temperature(from);
        harness
            .get_by_role_and_label(Role::Slider, "Temperature")
            .focus();
        harness.run();
        let modifiers = if shift {
            egui::Modifiers::SHIFT
        } else {
            egui::Modifiers::NONE
        };
        for darktable in steps {
            harness.key_press_modifiers(modifiers, key);
            harness.run();
            assert_eq!(*harness.state(), darktable, "from {from} by {key:?}");
        }
    }
}

/// Notches of the wheel in one event move `1 / value` all at once, as `_widget_scroll`
/// hands `_slider_add_step` them: two from 5000 K are 1/(1/5000 − 2e-6), 5051 K, where two
/// single steps would make 5050 K; with Shift 1/(1/5000 − 2e-5), 5556 K, not 5526 K.
#[test]
fn the_wheel_moves_a_temperature_s_mireds_all_at_once() {
    for (modifiers, darktable) in [
        (egui::Modifiers::NONE, 5051.0),
        (egui::Modifiers::SHIFT, 5556.0),
    ] {
        let mut harness = temperature(5000.0);
        harness
            .get_by_role_and_label(Role::Slider, "Temperature")
            .hover();
        harness.run();
        let event = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 2.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers,
        };
        harness.event_modifiers(event, modifiers);
        harness.run_steps(12);
        assert_eq!(*harness.state(), darktable, "{modifiers:?}");
    }
}

/// A screen reader's Increment and Decrement step a temperature by 1 mired too, not 1 K.
#[test]
fn a_screen_reader_steps_a_temperature_by_1_mired() {
    for (action, darktable) in [(Action::Increment, 5025.0), (Action::Decrement, 4975.0)] {
        let mut harness = temperature(5000.0);
        let (target_node, target_tree) = harness
            .get_by_role_and_label(Role::Slider, "Temperature")
            .accesskit_node()
            .locate();
        harness.event(egui::Event::AccessKitActionRequest(ActionRequest {
            action,
            target_node,
            target_tree,
            data: None,
        }));
        harness.run();
        assert_eq!(*harness.state(), darktable, "{action:?}");
    }
}

/// White Balance's Temperature from 1901 K to 25000 K by 1 mired, darktable master's
/// `dt_bauhaus_slider_set_step_reciprocal(…, 1e-6f)`, the wheel over it changing it plain,
/// at `from`, holding what it last set.
fn temperature(from: f64) -> Harness<'static, f64> {
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 60.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            set_wheel_scrolls_panel(ctx, false);
        })
        .build_ui_state(
            |ui, value: &mut f64| {
                let action = SliderRow::new("Temperature", *value, 1901.0..=25000.0)
                    .step(1.0)
                    .step_reciprocal(f64::from(1e-6f32))
                    .wheel(Wheel::Pointer)
                    .show(ui);
                if let Some(SliderAction::Set { value: set, .. }) = action {
                    *value = set;
                }
            },
            from,
        );
    harness.run();
    harness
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

/// The painted tracks White Balance's rows use, Temperature's from blue to amber and Tint's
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

/// A caller that writes back another value than the one dragged to, as Crop's margin past
/// its aspect: the pointer held still sends it once, the handle shows the written value,
/// and the release sends it once more, done.
#[test]
fn a_held_drag_the_caller_writes_back_is_sent_once_until_the_pointer_moves() {
    /// What the row shows, at least `FLOOR`, and every value it was sent.
    struct Floored {
        value: f64,
        sent: Vec<(f64, bool)>,
    }
    const FLOOR: f64 = 500.0;
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 60.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, state: &mut Floored| {
                let action = SliderRow::new("Focal length", state.value, 0.0..=1000.0)
                    .step(1.0)
                    .show(ui);
                if let Some(SliderAction::Set { value, done }) = action {
                    state.sent.push((value, done));
                    state.value = value.max(FLOOR);
                }
            },
            Floored {
                value: 800.0,
                sent: Vec::new(),
            },
        );
    harness.run();
    let track = harness
        .get_by_role_and_label(Role::Slider, "Focal length")
        .rect();
    let quarter = pos2(track.left() + 0.25 * track.width(), track.center().y);
    harness.drag_at(quarter);
    for _ in 0..5 {
        harness.run();
    }
    let held: Vec<_> = harness.state().sent.clone();
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(!held[0].1 && held[0].0 < FLOOR, "{held:?}");
    assert_eq!(harness.state().value, FLOOR);
    let shown = harness
        .get_by_role_and_label(Role::Slider, "Focal length")
        .accesskit_node()
        .numeric_value();
    assert_eq!(shown, Some(FLOOR), "the handle stays at the written value");

    harness.hover_at(quarter + egui::vec2(20.0, 0.0));
    harness.run();
    assert_eq!(harness.state().sent.len(), 2, "a move sends the new value");
    harness.drop_at(quarter + egui::vec2(20.0, 0.0));
    harness.run();
    let sent = &harness.state().sent;
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(sent[2].1, "the release is done: {sent:?}");
}
