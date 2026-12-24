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

//! A touch the system cancels on Android (decision 122, step 4): Android cancels the
//! touches of a window the system takes them from, as the app leaves the screen or a
//! system gesture begins, a back or home swipe that may start on a button, and egui-winit
//! then gives egui the pointer gone with no release, leaving the press held. Here:
//!
//! - **a drag under way** ends as a lifted finger would end it, where the finger last was,
//!   so its change completes, one history step that the session saves;
//! - **any other press** ends with no click: egui counts a release as a click unless the
//!   press moved further than its `max_click_dist` or was held past its
//!   `max_click_duration`, so the release comes after a move off the window, too far for a
//!   click, with nothing under it to hover, drag or click;
//! - **a press cancelled in the frame it began** never reaches egui.
//!
//! The app leaving the screen, winit's `Suspended`, which may come before Android's cancel,
//! ends a press held the same way (`android::pause`).

use eframe::egui;

/// Off the window: where a press the system cancelled is moved before its release, so
/// egui counts no click.
const AWAY: egui::Pos2 = egui::pos2(-1.0e4, -1.0e4);

/// Ends the press egui holds where this frame's input cancels a touch, or where the app
/// leaves the screen (`pausing`), unless the input releases it already: a drag under way
/// as a lifted finger ends it, any other press with no click; and drops a press this
/// frame's input cancels with it.
pub(crate) fn end_cancelled(ctx: &egui::Context, input: &mut egui::RawInput, pausing: bool) {
    let cancelled = input.events.iter().any(|event| {
        matches!(
            event,
            egui::Event::Touch {
                phase: egui::TouchPhase::Cancel,
                ..
            }
        )
    });
    if cancelled {
        drop_cancelled_press(input);
    }
    if !(cancelled || pausing) {
        return;
    }
    if ctx.dragged_id().is_some() {
        crate::window::release_after_drag(ctx, input);
        return;
    }
    let primary = egui::PointerButton::Primary;
    let released = input.events.iter().any(|event| {
        matches!(event, egui::Event::PointerButton { button, pressed: false, .. } if *button == primary)
    });
    if released || !ctx.input(|i| i.pointer.button_down(primary)) {
        return;
    }
    let release = egui::Event::PointerButton {
        pos: AWAY,
        button: primary,
        pressed: false,
        modifiers: ctx.input(|i| i.modifiers),
    };
    input
        .events
        .splice(0..0, [egui::Event::PointerMoved(AWAY), release]);
}

/// Drops the press of a touch cancelled in the frame it began: the input's last primary
/// press with no release after it.
fn drop_cancelled_press(input: &mut egui::RawInput) {
    let primary = egui::PointerButton::Primary;
    let last = input.events.iter().rposition(
        |event| matches!(event, egui::Event::PointerButton { button, .. } if *button == primary),
    );
    if let Some(at) = last
        && matches!(
            input.events[at],
            egui::Event::PointerButton { pressed: true, .. }
        )
    {
        input.events.remove(at);
    }
}

#[cfg(test)]
mod tests;
