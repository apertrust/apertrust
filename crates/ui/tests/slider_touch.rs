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

//! A slider row under a finger in Touch mode (decision 94; `docs/gui.md`, Touch mode's
//! gestures): a sideways drag anywhere on the row moves the value from where it is, a tap
//! changes nothing, a double-tap on the track resets, and a drag that starts vertical
//! scrolls the panel. Driven by a touch
//! screen's events, a touch with the pointer's press and moves egui-winit makes of it.
//! Standard's slider is the other tests'.

use apertrust_ui::components::{Mark, Marker, PanelBody, Quad, Section, SliderAction, SliderRow};
use apertrust_ui::testing::{harness, touch};
use apertrust_ui::{Icon, Mode, Theme};
use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// A slider, what it last reported, applied as the app would, and how many of its values
/// were sent done.
struct Exposure {
    value: f64,
    mark: Mark,
    last: Option<SliderAction>,
    done: usize,
}

/// Exposure from −4 to 4 at `value` in Touch mode, in a panel 150 points high that scrolls
/// up and down, a tall space under the row; under the panel a row that scrolls sideways, as
/// the Browser's does, its start labelled "Wide".
fn exposure(value: f64) -> Harness<'static, Exposure> {
    harness()
        .with_size(vec2(400.0, 200.0))
        // Frames a sixtieth of a second apart, so two taps make a double-tap (0.3 s).
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            |ui, state: &mut Exposure| {
                egui::ScrollArea::vertical()
                    .max_height(150.0)
                    .show(ui, |ui| {
                        let action = SliderRow::new("Exposure", state.value, -4.0..=4.0)
                            .step(0.01)
                            .decimals(2)
                            .mark(state.mark)
                            .show(ui);
                        match action {
                            Some(SliderAction::Set { value, done }) => {
                                state.value = value;
                                state.done += usize::from(done);
                            }
                            Some(SliderAction::ToggleKeep) => state.mark = Mark::Kept,
                            _ => {}
                        }
                        if action.is_some() {
                            state.last = action;
                        }
                        ui.add_space(1000.0);
                    });
                egui::ScrollArea::horizontal()
                    .id_salt("wide")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Wide");
                            ui.add_space(2000.0);
                        });
                    });
            },
            Exposure {
                value,
                mark: Mark::None,
                last: None,
                done: 0,
            },
        )
}

/// A finger pressed at `from` and moved by `by` in ten moves, then lifted.
fn drag(harness: &mut Harness<'_, Exposure>, from: Pos2, by: egui::Vec2) {
    touch(harness, TouchPhase::Start, from);
    for i in 1..=10 {
        touch(harness, TouchPhase::Move, from + by * (i as f32 / 10.0));
    }
    touch(harness, TouchPhase::End, from + by);
    harness.run();
}

/// The track's strip, as screen readers find the slider.
fn track(harness: &Harness<'_, Exposure>) -> egui::Rect {
    harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn a_sideways_drag_moves_the_value_by_the_drag_s_distance() {
    let mut harness = exposure(1.0);
    harness.run();
    let strip = track(&harness);
    // From the label, over the top line, well away from where 1 lies on the track: the
    // value moves from 1 by 60 points of the marker's travel, which spans 8 EV.
    let travel =
        Marker::default().travel(strip.x_range(), &apertrust_ui::theme(&harness.ctx).sizes);
    let from = pos2(strip.left() + 20.0, strip.top() - 20.0);
    touch(&mut harness, TouchPhase::Start, from);
    assert!(
        near(harness.state().value, 1.0),
        "{}",
        harness.state().value
    );
    for i in 1..=6 {
        touch(
            &mut harness,
            TouchPhase::Move,
            from + vec2(10.0 * i as f32, 0.0),
        );
    }
    let moved = (8.0 * 60.0 / f64::from(travel.span()) * 100.0).round() / 100.0;
    assert!(
        near(harness.state().value, 1.0 + moved),
        "{} for {moved}",
        harness.state().value
    );
    assert_eq!(
        harness.state().last,
        Some(SliderAction::Set {
            value: 1.0 + moved,
            done: false
        })
    );
    // Back to where it pressed: the value it started from, sent done as the finger lifts.
    touch(&mut harness, TouchPhase::Move, from);
    touch(&mut harness, TouchPhase::End, from);
    harness.run();
    assert_eq!(
        harness.state().last,
        Some(SliderAction::Set {
            value: 1.0,
            done: true
        })
    );
    // On the track too, leftwards, from wherever it presses.
    let at = pos2(strip.right() - 30.0, strip.center().y);
    drag(&mut harness, at, vec2(-60.0, 0.0));
    assert!(
        near(harness.state().value, 1.0 - moved),
        "{}",
        harness.state().value
    );
}

#[test]
fn a_tap_leaves_the_value_alone() {
    let mut harness = exposure(0.0);
    harness.run();
    let strip = track(&harness);
    // On the track three quarters along, where a click sets 2 in Standard, and on the top
    // line's empty middle.
    for at in [
        pos2(strip.left() + 0.75 * strip.width(), strip.center().y),
        pos2(strip.center().x, strip.top() - 20.0),
    ] {
        touch(&mut harness, TouchPhase::Start, at);
        touch(&mut harness, TouchPhase::Move, at + vec2(3.0, 0.0));
        touch(&mut harness, TouchPhase::End, at + vec2(3.0, 0.0));
        harness.run();
        assert_eq!(harness.state().value, 0.0, "{at:?}");
        assert_eq!(harness.state().last, None, "{at:?}");
    }
}

/// A double-tap on the track resets, as a double-click does in Standard, and sets nothing on
/// the way; on the top line's empty middle, where Standard's double-click does nothing, it
/// does nothing either.
#[test]
fn a_double_tap_on_the_track_resets() {
    let mut harness = exposure(1.0);
    harness.run();
    let strip = track(&harness);
    let tap = |harness: &mut Harness<'_, Exposure>, at: Pos2| {
        touch(harness, TouchPhase::Start, at);
        touch(harness, TouchPhase::End, at);
    };
    let middle = pos2(strip.center().x, strip.top() - 20.0);
    tap(&mut harness, middle);
    tap(&mut harness, middle);
    harness.run();
    assert_eq!(harness.state().last, None);
    // Half a second on, so the next tap starts afresh.
    for _ in 0..30 {
        harness.step();
    }
    let at = pos2(strip.left() + 0.75 * strip.width(), strip.center().y);
    tap(&mut harness, at);
    assert_eq!(harness.state().last, None);
    tap(&mut harness, at);
    harness.run();
    assert_eq!(harness.state().last, Some(SliderAction::Reset));
    assert_eq!(harness.state().value, 1.0);
}

/// A touch the system cancels mid-drag, as Android's back swipe does, ends it as a lifted
/// finger does (decision 122): the value it reached stays, sent done once, and the next
/// touch elsewhere starts afresh. So it does where the app's Android hook has given egui
/// the finger's release first, at the pointer's last place.
#[test]
fn a_cancelled_touch_keeps_the_value_it_reached_and_ends_the_drag() {
    for released in [false, true] {
        let mut harness = exposure(1.0);
        harness.run();
        let strip = track(&harness);
        let from = pos2(strip.left() + 20.0, strip.top() - 20.0);
        touch(&mut harness, TouchPhase::Start, from);
        for i in 1..=6 {
            touch(
                &mut harness,
                TouchPhase::Move,
                from + vec2(10.0 * i as f32, 0.0),
            );
        }
        let reached = harness.state().value;
        assert!(reached > 1.0, "{reached}");
        let last = from + vec2(60.0, 0.0);
        if released {
            // As `android_logic::touch::end_cancelled` gives it: the release first, where
            // the finger last was.
            harness.event(Event::PointerButton {
                pos: last,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            });
        }
        touch(&mut harness, TouchPhase::Cancel, last);
        harness.run();
        assert_eq!(
            harness.state().last,
            Some(SliderAction::Set {
                value: reached,
                done: true
            }),
            "released first: {released}"
        );
        assert_eq!(harness.state().done, 1, "released first: {released}");
        // A tap far along the track, then a vertical drag: neither sets anything.
        let at = pos2(strip.right() - 30.0, strip.center().y);
        touch(&mut harness, TouchPhase::Start, at);
        touch(&mut harness, TouchPhase::End, at);
        harness.run();
        drag(&mut harness, at, vec2(0.0, -40.0));
        assert_eq!(harness.state().value, reached, "released first: {released}");
        assert_eq!(harness.state().done, 1, "released first: {released}");
    }
}

/// A vertical drag that drifts sideways scrolls the panel up and down alone: the row that
/// scrolls sideways under it, drawn later, stays where it was.
#[test]
fn a_vertical_drag_s_drift_scrolls_no_sideways_area() {
    let mut harness = exposure(0.0);
    harness.run();
    let wide = harness.get_by_label("Wide").rect();
    let strip = track(&harness);
    drag(&mut harness, strip.center(), vec2(-30.0, -80.0));
    assert_eq!(harness.state().value, 0.0);
    assert!(track(&harness).top() < strip.top() - 70.0);
    assert_eq!(harness.get_by_label("Wide").rect(), wide);
}

/// The row's drag is neither a focus stop nor a node screen readers hear: Tab from the top
/// reaches the kept marker first, and no node without a name lies over the row.
#[test]
fn the_row_s_drag_is_no_focus_stop_and_no_node() {
    let mut harness = exposure(0.0);
    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();
    let focused = harness.get_by(|node| node.is_focused());
    assert_eq!(
        focused.accesskit_node().label().as_deref(),
        Some("Keep Exposure")
    );
    let strip = track(&harness);
    // At one pixel a point, as the harness draws, AccessKit's boxes are in points.
    let centre = egui::accesskit::Point::new(strip.center().x.into(), strip.center().y.into());
    let unnamed: Vec<_> = (harness.root().children_recursive())
        .map(|node| node.accesskit_node())
        .filter(|node| node.label().is_none())
        .filter_map(|node| Some((node.role(), node.bounding_box()?)))
        .filter(|(_, rect)| rect.contains(centre) && rect.height() < 100.0)
        .collect();
    assert!(unnamed.is_empty(), "{unnamed:?}");
}

#[test]
fn a_vertical_drag_scrolls_and_leaves_the_value_alone() {
    let mut harness = exposure(0.0);
    harness.run();
    let strip = track(&harness);
    // Up the row by 80 points, then sideways: it scrolls the panel, and stays a scroll.
    let from = pos2(strip.center().x, strip.center().y);
    touch(&mut harness, TouchPhase::Start, from);
    for i in 1..=8 {
        touch(
            &mut harness,
            TouchPhase::Move,
            from - vec2(0.0, 10.0 * i as f32),
        );
    }
    touch(&mut harness, TouchPhase::Move, from + vec2(60.0, -80.0));
    touch(&mut harness, TouchPhase::End, from + vec2(60.0, -80.0));
    harness.run();
    assert_eq!(harness.state().value, 0.0);
    assert_eq!(harness.state().last, None);
    let scrolled = strip.top() - track(&harness).top();
    assert!((scrolled - 80.0).abs() < 0.5, "{scrolled}");
}

/// The kept marker, 16 points wide as drawn, takes a finger's tap over a 44-point target,
/// whose edge keeps it as well as its middle.
#[test]
fn the_kept_marker_is_a_44_point_target() {
    let mut harness = exposure(0.0);
    harness.run();
    let marker = harness
        .get_by_role_and_label(Role::Button, "Keep Exposure")
        .rect();
    assert_eq!((marker.width(), marker.height()), (44.0, 44.0));
    let at = pos2(marker.left() + 2.0, marker.center().y);
    touch(&mut harness, TouchPhase::Start, at);
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
    assert_eq!(harness.state().last, Some(SliderAction::ToggleKeep));
    assert_eq!(harness.state().value, 0.0);
}

/// With a label long enough to fill the top line, the kept marker's 44-point target keeps
/// out of the quad's way, and so the value's after it: it ends before the quad, still 44
/// points wide.
#[test]
fn a_long_label_s_marker_target_stops_before_the_quad() {
    let mut harness = harness()
        .with_size(vec2(400.0, 120.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui(|ui| {
            let label = "Exposure compensation for the highlights of the brightest window";
            SliderRow::new(label, 0.0, -4.0..=4.0)
                .name("Exposure")
                .quad(Quad {
                    icon: Icon::Reset,
                    name: "Auto",
                    active: false,
                    enabled: true,
                    tip: None,
                    shows: false,
                })
                .show(ui);
        });
    harness.run();
    let marker = harness
        .get_by_role_and_label(Role::Button, "Keep Exposure")
        .rect();
    assert_eq!((marker.width(), marker.height()), (44.0, 44.0));
    let quad = harness.get_by_role_and_label(Role::Button, "Auto").rect();
    assert!(
        marker.right() <= quad.left(),
        "the marker's target {marker:?} runs over the quad at {quad:?}"
    );
}

/// The Tools panel in Touch mode, 300 points high, four open tools of three slider rows
/// each, so that it scrolls.
fn panel() -> Harness<'static, ()> {
    harness()
        .with_size(vec2(400.0, 300.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            |ui, _: &mut ()| {
                PanelBody::new().show(ui, |ui| {
                    for tool in ["Exposure", "Contrast", "Colour", "Detail"] {
                        Section::new(tool, true).show(ui, |ui| {
                            for row in ["one", "two", "three"] {
                                SliderRow::new(&format!("{tool} {row}"), 0.0, -4.0..=4.0).show(ui);
                            }
                        });
                    }
                });
            },
            (),
        )
}

/// A quick flick up from `at`, 120 points in six frames, then lifted: how far the panel
/// went with the finger, and how far it goes on in the half second after the lift.
fn flick(harness: &mut Harness<'_, ()>, at: Pos2) -> (f32, f32) {
    let top = |harness: &Harness<'_, ()>| {
        harness
            .get_by_role_and_label(Role::Slider, "Contrast one")
            .rect()
            .top()
    };
    let before = top(harness);
    touch(harness, TouchPhase::Start, at);
    for i in 1..=6 {
        touch(harness, TouchPhase::Move, at - vec2(0.0, 20.0 * i as f32));
    }
    touch(harness, TouchPhase::End, at - vec2(0.0, 120.0));
    let lifted = top(harness);
    for _ in 0..30 {
        harness.step();
    }
    (before - lifted, lifted - top(harness))
}

/// A quick vertical flick that starts on a slider row moves the Tools panel with the finger
/// and keeps it moving after the lift, as one that starts on a tool's header does: the row
/// hands the drag to the panel's scroll area once it is a scroll, with egui's fling.
#[test]
fn a_flick_from_a_slider_row_coasts_as_one_from_a_header_does() {
    let mut harness = panel();
    harness.run();
    let header = harness.get_by_label("Exposure").rect().center();
    let (with_header, after_header) = flick(&mut harness, header);
    let mut harness = panel();
    harness.run();
    let row = (harness.get_by_role_and_label(Role::Slider, "Exposure two"))
        .rect()
        .center();
    let (with_row, after_row) = flick(&mut harness, row);
    assert!(after_header > 20.0, "{after_header}");
    assert!(
        (with_row - with_header).abs() < 0.5 && (after_row - after_header).abs() < 0.5,
        "from a row {with_row} then {after_row}, from a header {with_header} then {after_header}"
    );
}
