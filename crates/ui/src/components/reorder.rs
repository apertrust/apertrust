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

//! Reordering the rows of a vertical list by a grip, with the rules of the Toolbar's customise
//! mode (`toolbar/edit.rs`, decision 92): a press lifts its row once it has moved [`LIFT`]
//! points, never by egui's held-press timer, and only the primary button's; Esc, taken so a
//! dialog does not close with it, or the window losing the focus, cancels the drag, which stays
//! cancelled until a new press; Alt+↑ and Alt+↓ on the focused row move it one place, the
//! keys the Toolbar's Alt+← and Alt+→ are. The row goes where the pointer lets go of it, once
//! taken out and put back, though the pointer moved on in the same frame, and a line shows
//! the place while it is dragged, where the pointer is. A list scrolled under the pointer during
//! the drag counts: the place is the row's own, in the list's coordinates.

use egui::{Key, Modifiers, PointerButton, Rect, Response, Sense, Stroke, Ui};

use crate::theme;

/// How far a press moves before it lifts its row, in points.
pub(crate) const LIFT: f32 = 6.0;

/// Lets the row `row`, at `at` of `len` in its list, whose grip is `grip`, be moved: by the
/// grip dragged up or down with the primary button, or by Alt+↑ and Alt+↓ while the row has
/// the focus. `pitch` is the distance from one row's top to the next's, the row's height
/// and the gap between rows. Returns the place it is to stand at once a drag is let go on
/// another one, or a key moves it. Esc while a drag is on cancels it and is taken, so a
/// dialog it would close stays open; the next Esc is the dialog's.
pub fn reorder(
    ui: &mut Ui,
    row: &Response,
    grip: Rect,
    (at, len): (usize, usize),
    pitch: f32,
) -> Option<usize> {
    let t = theme(ui.ctx());
    if row.has_focus() {
        let key = |key| ui.input_mut(|i| i.consume_key(Modifiers::ALT, key));
        if key(Key::ArrowUp) {
            return (at > 0).then(|| at - 1);
        }
        if key(Key::ArrowDown) {
            return (at + 1 < len).then_some(at + 1);
        }
    }
    let handle = ui.interact(
        grip.expand(t.spacing.xs),
        row.id.with("grip"),
        Sense::drag(),
    );
    let primary = PointerButton::Primary;
    let (grabbed, pressed, active) = (
        row.id.with("grabbed"),
        row.id.with("pressed"),
        row.id.with("active"),
    );
    // The window losing the focus cancels the drag, which stays cancelled until a new press
    // starts another.
    if !ui.input(|i| i.focused) {
        ui.data_mut(|d| d.insert_temp(active, false));
    }
    let pointer = ui.input(|i| i.pointer.interact_pos());
    if handle.drag_started() {
        // Only a drag by the primary button reorders: a secondary one is no one's here.
        let by_primary = handle.drag_started_by(primary);
        // From the press, not the frame the drag starts: egui starts it only once the
        // pointer has moved past its click distance.
        let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        let y = origin.map_or(0.0, |p| p.y);
        ui.data_mut(|d| {
            // Where the press was inside the row, so the row's later place, as the list
            // scrolls under the pointer, counts, and where on the screen, for the lift.
            d.insert_temp(grabbed, y - row.rect.top());
            d.insert_temp(pressed, y);
            d.insert_temp(active, by_primary);
        });
    }
    if !(handle.dragged() || handle.drag_stopped())
        || !ui.data(|d| d.get_temp(active)).unwrap_or(false)
    {
        return None;
    }
    // Esc cancels the drag, which egui ends as the key comes, and the key is taken, so the
    // dialog the row is in stays; the next Esc is the dialog's.
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        ui.data_mut(|d| d.insert_temp(active, false));
        return None;
    }
    // Held, the pointer where it is; let go, where it was let go, though it moved on in the
    // same pass.
    let at_pointer = if handle.drag_stopped_by(primary) {
        ui.input(super::steps::released_at).or(pointer)
    } else {
        pointer
    };
    let y = at_pointer.map_or(0.0, |p| p.y);
    let (inside, screen): (f32, f32) = ui.data(|d| {
        (
            d.get_temp(grabbed).unwrap_or_default(),
            d.get_temp(pressed).unwrap_or_default(),
        )
    });
    // The row's distance from where it was grabbed, in the list's own coordinates: the row
    // moves with the list, so a list scrolled under a pointer that stays still moves the
    // place the drop lands at as the pointer's own travel does.
    let moved = y - row.rect.top() - inside;
    // The lift counts the pointer's travel on the screen since the press.
    let lifted = (y - screen).abs() >= LIFT;
    let to =
        (at as f32 + (moved / pitch).round()).clamp(0.0, len.saturating_sub(1) as f32) as usize;
    if handle.dragged() && lifted && to != at {
        // Where it will stand, between its neighbours: half a pitch past the row it lands on.
        let edge = if to > at { pitch / 2.0 } else { -pitch / 2.0 };
        let y = row.rect.center().y + (to as f32 - at as f32) * pitch + edge;
        ui.painter()
            .hline(row.rect.x_range(), y, Stroke::new(2.0, t.colors.accent));
    }
    if !handle.drag_stopped_by(primary) {
        return None;
    }
    (lifted && to != at).then_some(to)
}

#[cfg(test)]
mod tests;
