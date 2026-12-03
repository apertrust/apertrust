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

use eframe::egui;

use super::*;

/// A button's place, and the finger's on it.
const BUTTON: egui::Rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(100.0, 40.0));
const ON_BUTTON: egui::Pos2 = egui::pos2(20.0, 20.0);

/// A slider's place, egui laying it out at its top left, and the finger's on it.
const SLIDER: egui::Rect =
    egui::Rect::from_min_max(egui::pos2(0.0, 100.0), egui::pos2(300.0, 140.0));
const ON_SLIDER: egui::Pos2 = egui::pos2(30.0, 108.0);

/// What a frame of a button and a slider saw: whether the button was clicked, whether the
/// slider's drag stopped, and the slider's value after it.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Seen {
    clicked: bool,
    drag_stopped: bool,
    value: f32,
}

/// A window of a button and a slider, its frames run with the input given, after
/// [`end_cancelled`] as the app's hook runs it.
struct Window {
    ctx: egui::Context,
    value: f32,
}

impl Window {
    fn new() -> Self {
        let mut window = Window {
            ctx: egui::Context::default(),
            value: 0.5,
        };
        window.frame(Vec::new(), false);
        window
    }

    /// A frame of `events`, the app leaving the screen where `pausing`.
    fn frame(&mut self, events: Vec<egui::Event>, pausing: bool) -> Seen {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        end_cancelled(&self.ctx, &mut input, pausing);
        let mut seen = Seen::default();
        let value = &mut self.value;
        let mut output = self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                seen.clicked = ui.put(BUTTON, egui::Button::new("b")).clicked();
                let slider = egui::Slider::new(value, 0.0..=1.0).show_value(false);
                seen.drag_stopped = ui.put(SLIDER, slider).drag_stopped();
            });
        });
        output.textures_delta.clear();
        seen.value = self.value;
        seen
    }

    fn held(&self) -> bool {
        self.ctx.input(|i| i.pointer.primary_down())
    }
}

fn press(at: egui::Pos2) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(at),
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

/// What egui-winit gives as Android cancels the touch: the touch cancelled, and the
/// pointer gone with no release.
fn cancel(at: egui::Pos2) -> Vec<egui::Event> {
    vec![
        egui::Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(0),
            phase: egui::TouchPhase::Cancel,
            pos: at,
            force: None,
        },
        egui::Event::PointerGone,
    ]
}

/// A back or home swipe starting on a button: a press, a small move, then the system's
/// cancel. The button is not clicked, and nothing stays held.
#[test]
fn a_cancelled_press_on_a_button_clicks_nothing() {
    let mut window = Window::new();
    window.frame(press(ON_BUTTON), false);
    let nudged = ON_BUTTON + egui::vec2(2.0, 0.0);
    window.frame(vec![egui::Event::PointerMoved(nudged)], false);
    assert!(window.held());
    let seen = window.frame(cancel(nudged), false);
    assert!(!seen.clicked, "{seen:?}");
    assert!(!window.held());
    assert!(!window.frame(Vec::new(), false).clicked);
}

/// A slider dragged, then the system's cancel: the drag ends where the finger last was,
/// its value kept, as a lifted finger would end it.
#[test]
fn a_cancelled_drag_on_a_slider_ends_it_where_it_was() {
    let mut window = Window::new();
    window.frame(press(ON_SLIDER), false);
    let dragged = ON_SLIDER + egui::vec2(30.0, 0.0);
    let moved = window.frame(vec![egui::Event::PointerMoved(dragged)], false);
    assert!(moved.value > 0.5, "{moved:?}");
    assert!(window.ctx.dragged_id().is_some());
    let seen = window.frame(cancel(dragged), false);
    assert!(seen.drag_stopped, "{seen:?}");
    assert_eq!(seen.value, moved.value);
    assert!(!window.held());
}

/// A press and its cancel in one frame: dropped, so the button is neither clicked nor
/// held.
#[test]
fn a_press_cancelled_in_its_own_frame_never_reaches_egui() {
    let mut window = Window::new();
    let mut events = press(ON_BUTTON);
    events.extend(cancel(ON_BUTTON));
    let seen = window.frame(events, false);
    assert!(!seen.clicked, "{seen:?}");
    assert!(!window.held());
    assert!(!window.frame(Vec::new(), false).clicked);
}

/// The app leaving the screen ends what is held as a cancel does: a drag where it was, a
/// press on a button with no click.
#[test]
fn the_pause_ends_a_drag_and_clicks_nothing() {
    let mut window = Window::new();
    window.frame(press(ON_SLIDER), false);
    let dragged = ON_SLIDER + egui::vec2(30.0, 0.0);
    let moved = window.frame(vec![egui::Event::PointerMoved(dragged)], false);
    let seen = window.frame(Vec::new(), true);
    assert!(seen.drag_stopped && seen.value == moved.value, "{seen:?}");
    assert!(!window.held());

    let mut window = Window::new();
    window.frame(press(ON_BUTTON), false);
    let seen = window.frame(Vec::new(), true);
    assert!(!seen.clicked && !window.held(), "{seen:?}");
}

/// A touch held but not cancelled goes on, and a cancel with nothing held adds nothing.
#[test]
fn nothing_cancelled_nothing_ended() {
    let mut window = Window::new();
    window.frame(press(ON_SLIDER), false);
    window.frame(Vec::new(), false);
    assert!(window.held());

    let mut window = Window::new();
    let seen = window.frame(cancel(ON_BUTTON), false);
    assert!(!seen.clicked && !window.held(), "{seen:?}");
}
