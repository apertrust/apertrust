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

//! The slider popup (decisions 40 and 42; `docs/gui.md`, The slider popup): a right-click on
//! the row, or Shift+F10 on its track, opens a square over the row; the value follows the
//! pointer live, a release keeps it, a press outside or Escape puts back what it opened
//! with, and a popup that never moved says nothing.

use apertrust_ui::components::{SliderAction, SliderRow};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme, Tip as _};
use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// A slider, and every action it reported.
struct Exposure {
    value: f64,
    /// Where the row begins.
    row: Pos2,
    actions: Vec<SliderAction>,
}

fn exposure() -> Harness<'static, Exposure> {
    let mut harness = harness()
        .with_size(vec2(400.0, 300.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, state: &mut Exposure| {
                ui.add_space(100.0);
                ui.set_max_width(160.0);
                state.row = ui.cursor().min;
                let action = SliderRow::new("Exposure", state.value, -4.0..=4.0)
                    .step(0.01)
                    .decimals(2)
                    .show(ui);
                if let Some(action) = action {
                    match action {
                        SliderAction::Set { value, .. } | SliderAction::Cancel { value } => {
                            state.value = value;
                        }
                        SliderAction::Reset => state.value = 0.0,
                        SliderAction::ToggleKeep | SliderAction::Quad | SliderAction::Picker(_) => {
                        }
                    }
                    state.actions.push(action);
                }
            },
            Exposure {
                value: 1.0,
                row: Pos2::ZERO,
                actions: Vec::new(),
            },
        );
    harness.run();
    harness
}

fn track(harness: &Harness<'_, Exposure>) -> egui::Rect {
    harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect()
}

fn button(harness: &mut Harness<'_, Exposure>, at: Pos2, button: PointerButton, pressed: bool) {
    harness.hover_at(at);
    harness.run();
    harness.event(Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

/// Opens the popup with a right-click on the track and leaves the pointer there.
fn open(harness: &mut Harness<'_, Exposure>) -> Pos2 {
    let at = track(harness).center();
    open_at(harness, at)
}

/// Opens the popup with a right-click at `at` and leaves the pointer there.
fn open_at(harness: &mut Harness<'_, Exposure>, at: Pos2) -> Pos2 {
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run();
    at
}

fn is_open(harness: &Harness<'_, Exposure>) -> bool {
    harness
        .query_by_role_and_label(Role::Group, "Exposure")
        .is_some()
}

#[test]
fn a_right_click_on_the_row_opens_the_popup_and_sets_nothing() {
    let mut harness = exposure();
    open(&mut harness);
    assert!(is_open(&harness));
    assert!(harness.state().actions.is_empty());
}

#[test]
fn the_value_follows_the_pointer_live_and_a_release_keeps_it() {
    let mut harness = exposure();
    let at = open(&mut harness);
    let to = at + vec2(60.0, 0.0);
    button(&mut harness, to, PointerButton::Primary, true);
    assert!(
        matches!(
            harness.state().actions.last(),
            Some(SliderAction::Set { done: false, .. })
        ),
        "{:?}",
        harness.state().actions
    );
    let held = harness.state().value;
    assert!(held > 1.0, "{held}");
    button(&mut harness, to, PointerButton::Primary, false);
    assert!(!is_open(&harness));
    assert!(
        matches!(
            harness.state().actions.last(),
            Some(SliderAction::Set { done: true, .. })
        ),
        "{:?}",
        harness.state().actions
    );
    assert!((harness.state().value - held).abs() < 0.5);
}

/// The window's pixels that are outside `frame`, the popup's, as the harness draws them.
fn outside(harness: &mut Harness<'_, Exposure>, frame: egui::Rect) -> Vec<u8> {
    let image = harness.render().expect("rendered");
    let scale = image.width() as f32 / 400.0;
    let inside = egui::Rect::from_min_max(frame.min * scale, frame.max * scale);
    let mut kept = Vec::new();
    for (x, y, pixel) in image.enumerate_pixels() {
        if !inside.contains(pos2(x as f32 + 0.5, y as f32 + 0.5)) {
            kept.extend_from_slice(&pixel.0);
        }
    }
    kept
}

/// The fan and the value's line are cut at the popup's edges, as darktable's are by its
/// window: with the value moved far from where the popup opened, whose line then curves
/// out past the width, nothing is drawn beside the popup.
#[test]
fn a_value_far_from_where_it_opened_draws_nothing_outside_the_popup() {
    let mut harness = exposure();
    let strip = track(&harness);
    let at = open(&mut harness);
    // The popup's content is the row's width square from its top left, its frame a margin
    // round it, which the stroke may add a point to.
    let margin = Theme::default().spacing.s + 2.0;
    let frame = egui::Rect::from_min_size(harness.state().row, vec2(160.0, 160.0)).expand(margin);
    let unmoved = outside(&mut harness, frame);
    for to in [strip.right() - 12.0, strip.left() + 12.0] {
        let mut moved = exposure();
        open(&mut moved);
        button(&mut moved, pos2(to, at.y), PointerButton::Primary, true);
        assert!(
            (moved.state().value - 1.0).abs() > 2.0,
            "{}",
            moved.state().value
        );
        assert!(
            outside(&mut moved, frame) == unmoved,
            "something is drawn outside the popup with the value at {}",
            moved.state().value
        );
    }
}

#[test]
fn opened_on_the_marker_the_value_follows_the_first_move_either_way() {
    for dx in [-30.0, 30.0] {
        let mut harness = exposure();
        // At 0 the marker sits at the middle of the track; the right-click lands on it, a
        // little right of its line.
        harness.state_mut().value = 0.0;
        harness.run();
        let on_the_marker = track(&harness).center() + vec2(3.0, 0.0);
        let at = open_at(&mut harness, on_the_marker);
        harness.hover_at(at + vec2(dx, 0.0));
        harness.run();
        let value = harness.state().value;
        assert!(value * f64::from(dx) > 0.0, "a move of {dx}: {value}");
    }
}

#[test]
fn opened_on_the_marker_the_value_waits_for_the_pointer_to_move() {
    let mut harness = exposure();
    harness.state_mut().value = 0.0;
    harness.run();
    let on_the_marker = track(&harness).center() + vec2(3.0, 0.0);
    open_at(&mut harness, on_the_marker);
    // Repaints with the pointer where it opened the popup move nothing.
    for _ in 0..3 {
        harness.hover_at(on_the_marker);
        harness.run();
    }
    assert!(is_open(&harness));
    assert_eq!(harness.state().value, 0.0);
    assert!(harness.state().actions.is_empty());
}

#[test]
fn opened_away_from_the_marker_the_value_waits_for_the_pointer_to_cross_its_line() {
    // At 1 the marker sits right of the middle, where `open` right-clicks; moving left
    // never crosses its line.
    let mut harness = exposure();
    let at = open(&mut harness);
    harness.hover_at(at + vec2(-30.0, 0.0));
    harness.run();
    assert_eq!(harness.state().value, 1.0);
    assert!(harness.state().actions.is_empty());
}

#[test]
fn escape_after_a_move_puts_back_the_value_it_opened_with() {
    let mut harness = exposure();
    let at = open(&mut harness);
    button(
        &mut harness,
        at + vec2(60.0, 0.0),
        PointerButton::Primary,
        true,
    );
    assert!(harness.state().value > 1.0);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!is_open(&harness));
    assert_eq!(
        harness.state().actions.last(),
        Some(&SliderAction::Cancel { value: 1.0 })
    );
    assert_eq!(harness.state().value, 1.0);
}

#[test]
fn a_popup_that_never_moved_says_nothing() {
    let mut harness = exposure();
    open(&mut harness);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!is_open(&harness));
    assert!(harness.state().actions.is_empty());
    assert_eq!(harness.state().value, 1.0);
}

#[test]
fn a_press_outside_cancels() {
    let mut harness = exposure();
    let at = open(&mut harness);
    // The pointer crossing the fan's lines moves the value, no button held.
    harness.hover_at(at + vec2(60.0, 0.0));
    harness.run();
    assert!(harness.state().value > 1.0, "{}", harness.state().value);
    // Well beyond the square, which is as wide as the row.
    button(
        &mut harness,
        pos2(380.0, 20.0),
        PointerButton::Primary,
        true,
    );
    assert!(!is_open(&harness));
    assert_eq!(
        harness.state().actions.last(),
        Some(&SliderAction::Cancel { value: 1.0 })
    );
}

#[test]
fn shift_f10_on_the_focused_track_opens_it_and_enter_keeps_the_value_unmoved_as_nothing() {
    let mut harness = exposure();
    harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, egui::Key::F10);
    harness.run();
    assert!(is_open(&harness));
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(!is_open(&harness));
    assert!(harness.state().actions.is_empty());
}

#[test]
fn the_focus_goes_back_to_the_track_after_a_key_but_stays_where_a_press_outside_leaves_it() {
    for escape in [true, false] {
        let mut harness = harness()
            .with_size(vec2(400.0, 300.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui(|ui| {
                ui.set_max_width(160.0);
                SliderRow::new("Exposure", 1.0, -4.0..=4.0).show(ui);
                ui.add_space(100.0);
                ui.text_edit_singleline(&mut String::new()).widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Elsewhere")
                });
            });
        harness.run();
        harness
            .get_by_role_and_label(Role::Slider, "Exposure")
            .focus();
        harness.run();
        harness.key_press_modifiers(Modifiers::SHIFT, egui::Key::F10);
        harness.run();
        // Something else takes the focus while the popup is open, as a press on it does.
        harness.get_by_label("Elsewhere").focus();
        harness.run();
        if escape {
            harness.key_press(egui::Key::Escape);
        } else {
            harness.event(Event::PointerButton {
                pos: pos2(380.0, 20.0),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            });
        }
        harness.run();
        let on_track = harness
            .get_all_by_role_and_label(Role::Slider, "Exposure")
            .any(|slider| slider.accesskit_node().is_focused());
        assert_eq!(on_track, escape, "escape: {escape}");
    }
}

#[test]
fn a_disabled_row_opens_nothing() {
    let mut harness = harness()
        .with_size(vec2(400.0, 300.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(|ui| {
            SliderRow::new("Exposure", 1.0, -4.0..=4.0)
                .enabled(false)
                .show(ui);
        });
    harness.run();
    let at = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect()
        .center();
    harness.event(Event::PointerMoved(at));
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.run();
    }
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Exposure")
            .is_none()
    );
}

/// The popup open over `value` of Exposure, the pointer on its track, `row_y` points down
/// the window, in the theme `which` and the language `locale`.
fn photograph(which: Builtin, locale: Locale, row_y: f32, name: &str) {
    let mut harness = harness()
        .with_size(vec2(320.0, 300.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_locale(ctx, locale);
        })
        .build_ui(move |ui| {
            ui.add_space(row_y);
            ui.set_max_width(240.0);
            SliderRow::new("Exposure", 1.0, -4.0..=4.0)
                .step(0.01)
                .decimals(2)
                .unit("unit-ev-value")
                .show(ui);
        });
    harness.run();
    let at = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect()
        .center();
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run();
    harness.hover_at(at + vec2(30.0, 40.0));
    harness.run();
    harness.snapshot(name);
}

#[test]
fn the_popup_in_the_dark_theme() {
    photograph(Builtin::Dark, Locale::EnGb, 60.0, "slider-popup-dark");
}

#[test]
fn the_popup_in_the_light_theme() {
    photograph(Builtin::Light, Locale::EnGb, 60.0, "slider-popup-light");
}

#[test]
fn the_popup_in_the_pseudo_locale() {
    photograph(Builtin::Dark, Locale::Pseudo, 60.0, "slider-popup-pseudo");
}

/// A row near the window's bottom: the popup moves up to stay whole.
#[test]
fn a_row_near_the_bottom_opens_the_popup_moved_up() {
    photograph(Builtin::Dark, Locale::EnGb, 250.0, "slider-popup-bottom");
}

/// While the popup is open, a control beside it, near enough that the pointer on it keeps
/// the popup open, shows no tooltip, and shows it again once the popup closes
/// (`docs/gui.md`, Popups).
#[test]
fn while_the_popup_is_open_no_control_outside_it_shows_a_tooltip() {
    const ELSEWHERE: &str = "Elsewhere";
    const ITS_TIP: &str = "A control above the row";
    let mut harness = harness()
        .with_size(vec2(400.0, 300.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            |ui, value: &mut f64| {
                ui.add_space(100.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui(vec2(160.0, 40.0), |ui| {
                        let row = SliderRow::new("Exposure", *value, -4.0..=4.0).show(ui);
                        if let Some(
                            SliderAction::Set { value: set, .. }
                            | SliderAction::Cancel { value: set },
                        ) = row
                        {
                            *value = set;
                        }
                    });
                    ui.add_space(20.0);
                    ui.button(ELSEWHERE).tip(ITS_TIP);
                });
            },
            1.0,
        );
    harness.run();
    // The button's left edge, the nearest to the popup.
    let hover = |harness: &mut Harness<'_, f64>| {
        let at = harness.get_by_label(ELSEWHERE).rect().left_center() + vec2(2.0, 0.0);
        harness.hover_at(at);
        harness.run();
        harness.run();
    };
    let tip_shown = |harness: &Harness<'_, f64>| harness.query_by_label(ITS_TIP).is_some();
    hover(&mut harness);
    assert!(tip_shown(&harness), "before the popup opens");

    let at = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect()
        .center();
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run();
    let open = |harness: &Harness<'_, f64>| {
        harness
            .query_by_role_and_label(Role::Group, "Exposure")
            .is_some()
    };
    assert!(open(&harness), "the popup opens");
    hover(&mut harness);
    assert!(open(&harness), "a hover leaves it open");
    assert!(!tip_shown(&harness), "outside the open popup");

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!open(&harness), "the popup closes");
    hover(&mut harness);
    assert!(tip_shown(&harness), "once the popup closes");
}
