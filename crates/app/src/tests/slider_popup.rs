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

//! The slider popup in the Tools panel (decision 42; `docs/gui.md`, The slider popup): the
//! photo follows it live as `SetControl { done: false }`, a release sends the last done,
//! and a cancel sends `CancelGesture` for its tool and shows the tool as it was.

use super::*;
use crate::popups::Native;
use apertrust_ui::components::{SliderCurve, Track};
use apertrust_ui::popup::Request;
use apertrust_ui::popup::Service as _;
use apertrust_ui::popup::slider::Spec;
use egui::{Rect, pos2, vec2};

/// Opens the popup of Exposure's slider with a right-click and returns the track's centre.
fn open_popup(harness: &mut Harness<'_, Bench>) -> egui::Pos2 {
    let at = harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .rect()
        .center();
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run();
    at
}

/// The app with Exposure's section open.
fn exposure_open() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.set_section_open("exposure", true);
    harness.run();
    harness
}

fn sets(harness: &Harness<'_, Bench>) -> Vec<(f32, bool)> {
    harness
        .state()
        .commands()
        .into_iter()
        .filter_map(|command| match command {
            Command::SetControl {
                tool,
                value: ControlValue::Number(value),
                done,
                ..
            } if tool == "exposure" => Some((value, done)),
            _ => None,
        })
        .collect()
}

fn cancels(harness: &Harness<'_, Bench>) -> usize {
    harness
        .state()
        .commands()
        .iter()
        .filter(|command| matches!(command, Command::CancelGesture { tool } if tool == "exposure"))
        .count()
}

#[test]
fn the_photo_follows_the_popup_live() {
    let mut harness = exposure_open();

    let at = open_popup(&mut harness);
    assert!(sets(&harness).is_empty());
    harness.hover_at(at + egui::vec2(-100.0, 0.0));
    harness.run();
    let live = sets(&harness);
    assert!(
        !live.is_empty() && live.iter().all(|(_, done)| !done),
        "{live:?}"
    );
    // A release keeps it: the last value goes done.
    harness.event(egui::Event::PointerButton {
        pos: at + egui::vec2(-100.0, 0.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos: at + egui::vec2(-100.0, 0.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    assert!(
        sets(&harness).last().is_some_and(|(_, done)| *done),
        "{:?}",
        sets(&harness)
    );
    assert_eq!(cancels(&harness), 0);
}

#[test]
fn a_cancelled_popup_sends_cancel_gesture_for_its_tool() {
    let mut harness = exposure_open();

    let before = exposure_slider(&harness);
    let at = open_popup(&mut harness);
    harness.hover_at(at + egui::vec2(-100.0, 0.0));
    harness.run();
    assert!(!sets(&harness).is_empty());
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(cancels(&harness), 1);
    assert!(sets(&harness).iter().all(|(_, done)| !done));
    // The tool shows as it was, with no report yet.
    assert_eq!(exposure_slider(&harness), before);
}

#[test]
fn typing_in_the_popup_sends_one_set_control_done() {
    let mut harness = exposure_open();

    open_popup(&mut harness);
    harness.event(egui::Event::Text("1.5".to_owned()));
    harness.run();
    // A number typed is the popup's own until Enter sets it.
    assert!(sets(&harness).is_empty());
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(sets(&harness), [(1.5, true)]);
    assert_eq!(cancels(&harness), 0);
}

#[test]
fn a_step_by_key_sends_set_control_live() {
    let mut harness = exposure_open();

    open_popup(&mut harness);
    harness.key_press(Key::ArrowUp);
    harness.run();
    let live = sets(&harness);
    assert!(matches!(live.as_slice(), [(_, false)]), "{live:?}");
    // One step back down goes to where it opened, below the one up.
    harness.key_press(Key::ArrowDown);
    harness.run();
    let live = sets(&harness);
    assert!(
        matches!(live.as_slice(), [(up, false), (down, false)] if up > down),
        "{live:?}"
    );
}

#[test]
fn a_popup_that_never_moved_sends_nothing() {
    let mut harness = exposure_open();

    let before = exposure_slider(&harness);
    open_popup(&mut harness);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(sets(&harness).is_empty());
    assert_eq!(cancels(&harness), 0);
    assert_eq!(exposure_slider(&harness), before);
}

#[test]
fn shift_f10_and_the_menu_key_reach_no_action_from_a_focused_slider() {
    let mut harness = exposure_open();

    harness
        .get_by_role_and_label(Role::Slider, "Exposure")
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F10);
    harness.run();
    // The slider's own popup opens, not the photo's menu.
    harness.get_by_role_and_label(Role::Group, "Exposure");
    assert!(harness.state().commands().is_empty());
}

/// Export's quality is a setting kept as it moves; its popup's cancel writes the value it
/// opened with back.
#[test]
fn export_s_slider_cancel_puts_its_value_back() {
    let mut harness = dialogged(with_alerts());
    harness.run();
    // Cmd+E reveals the tool.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(4);
    let quality =
        |harness: &Harness<'_, Dialogged>| harness.state().export.tool.values().jpeg_quality;
    let before = quality(&harness);
    let track = harness
        .get_by_role_and_label(Role::Slider, "Quality")
        .rect();
    let at = track.center();
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run();
    // The pointer sweeps across the line through the value, a frame at a time.
    let mut moved = false;
    for x in [0.2, 0.4, 0.6, 0.8, 0.9, 0.99] {
        harness.hover_at(egui::pos2(egui::lerp(track.x_range(), x), at.y));
        harness.run();
        moved |= quality(&harness) != before;
    }
    assert!(moved, "the popup moves it live");
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(quality(&harness), before);
}

/// The slider popup holds a control and has no AppKit counterpart: it is drawn on every
/// platform.
#[test]
fn the_mac_s_service_never_takes_a_slider_popup() {
    let anchor = Rect::from_min_size(pos2(100.0, 40.0), vec2(240.0, 22.0));
    let spec = Spec {
        row: anchor,
        label: anchor,
        value_at: anchor,
        strip: anchor,
        line: anchor,
        text: "Exposure".to_owned(),
        name: "Exposure".to_owned(),
        value: 0.0,
        low: -4.0,
        high: 4.0,
        min: -4.0,
        max: 4.0,
        decimals: 2,
        step: 0.01,
        unit: None,
        signed: true,
        track: Track::Plain,
        fill: false,
        curve: SliderCurve::Linear,
        keyboard: false,
    };
    let request = Request::slider(anchor, "Exposure", spec);
    assert!(!Native::default().takes(&request));
}
