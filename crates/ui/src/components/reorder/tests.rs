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

//! The reorder helper on a list of five rows with a gap between them: the place a drag lands
//! is counted in the row pitch, not the row's height, and where the pointer let go, not where
//! it moved to in the same frame; only the primary button drags; Esc cancels a drag and is
//! taken, so a dialog it would close does not see it, and so does the window losing the focus,
//! until a new press; a list scrolled during a drag counts.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Sense, pos2, vec2};
use egui_kittest::Harness;

use super::reorder;
use crate::testing::harness;

const ROWS: usize = 5;
const HIGH: f32 = 20.0;
const GAP: f32 = 16.0;
/// From one row's top to the next's.
const PITCH: f32 = HIGH + GAP;
/// A move that lifts a row.
const LIFT_MOVE: f32 = 8.0;

/// What the list drew and was told.
#[derive(Default)]
struct List {
    moved: Option<usize>,
    /// Where each row's top was drawn.
    tops: Vec<f32>,
    /// Whether an Esc press was still there for the host after the rows, in any frame.
    escape_left: bool,
    /// How tall the scroll area round the rows is, and how far it is scrolled.
    view: f32,
    scroll: f32,
}

fn list() -> Harness<'static, List> {
    scrolled(300.0)
}

/// The list in a scroll area `view` points tall, which `List::scroll` scrolls.
fn scrolled(view: f32) -> Harness<'static, List> {
    let list = List {
        view,
        ..List::default()
    };
    let mut harness = harness().with_size(vec2(300.0, 300.0)).build_ui_state(
        |ui, list: &mut List| {
            ui.spacing_mut().item_spacing.y = GAP;
            list.tops.clear();
            egui::ScrollArea::vertical()
                .max_height(list.view)
                .vertical_scroll_offset(list.scroll)
                .show(ui, |ui| {
                    for at in 0..ROWS {
                        let rect = ui.allocate_space(vec2(200.0, HIGH)).1;
                        let id = egui::Id::unique(("row", at));
                        let row = ui.interact(rect, id, Sense::click());
                        list.tops.push(rect.top());
                        let grip = egui::Rect::from_min_size(rect.min, vec2(16.0, HIGH));
                        if let Some(to) = reorder(ui, &row, grip, (at, ROWS), PITCH) {
                            list.moved = Some(to);
                        }
                    }
                });
            list.escape_left |= ui.input(|i| i.key_pressed(Key::Escape));
        },
        list,
    );
    harness.run();
    harness
}

/// The centre of row `at`'s grip.
fn grip(harness: &Harness<'static, List>, at: usize) -> Pos2 {
    pos2(8.0, harness.state().tops[at] + HIGH / 2.0)
}

fn press(harness: &mut Harness<'static, List>, pos: Pos2, button: PointerButton, pressed: bool) {
    harness.event(Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

/// Drags from `from` to `to` in steps, with `button`, letting go at the end.
fn drag(harness: &mut Harness<'static, List>, from: Pos2, to: Pos2, button: PointerButton) {
    harness.hover_at(from);
    harness.run();
    press(harness, from, button, true);
    for step in 1..=4 {
        harness.event(Event::PointerMoved(
            from + (to - from) * (step as f32 / 4.0),
        ));
        harness.run();
    }
    press(harness, to, button, false);
}

/// Two pitches down lands two places down, however wide the gap: a count of row heights
/// would land past it.
#[test]
fn a_drag_is_counted_in_row_pitches() {
    let mut harness = list();
    let from = grip(&harness, 1);
    drag(
        &mut harness,
        from,
        from + vec2(0.0, 2.0 * PITCH),
        PointerButton::Primary,
    );
    assert_eq!(harness.state().moved, Some(3));
}

/// A drag with another button than the primary moves nothing.
#[test]
fn only_the_primary_button_drags() {
    let mut harness = list();
    let from = grip(&harness, 1);
    drag(
        &mut harness,
        from,
        from + vec2(0.0, 2.0 * PITCH),
        PointerButton::Secondary,
    );
    assert_eq!(harness.state().moved, None);
}

/// Esc in the middle of a drag cancels it, even though the button is let go elsewhere, and
/// the key is taken: nothing is left of it for what comes after the rows.
#[test]
fn escape_cancels_a_drag_and_is_taken() {
    let mut harness = list();
    let from = grip(&harness, 1);
    let to = from + vec2(0.0, 2.0 * PITCH);
    harness.hover_at(from);
    harness.run();
    press(&mut harness, from, PointerButton::Primary, true);
    harness.event(Event::PointerMoved(to));
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!harness.state().escape_left, "the drag took the Esc");
    press(&mut harness, to, PointerButton::Primary, false);
    assert_eq!(harness.state().moved, None);
    // With no drag on, the Esc is left for the host.
    harness.state_mut().escape_left = false;
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().escape_left);
}

/// A drag lets go where the pointer was let go, though it moved on in the same frame: the
/// row lands at the release, not where the pointer then was.
#[test]
fn a_drop_lands_where_the_pointer_let_go() {
    let mut harness = list();
    let from = grip(&harness, 1);
    let let_go = from + vec2(0.0, 2.0 * PITCH);
    harness.hover_at(from);
    harness.run();
    press(&mut harness, from, PointerButton::Primary, true);
    harness.event(Event::PointerMoved(let_go));
    harness.run();
    // Both in one frame, which `Harness::event` would not do: it gives each its own.
    let events = &mut harness.input_mut().events;
    events.push(Event::PointerButton {
        pos: let_go,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    events.push(Event::PointerMoved(from + vec2(0.0, 3.0 * PITCH)));
    harness.run();
    assert_eq!(harness.state().moved, Some(3));
}

/// The window losing the focus in the middle of a drag cancels it, though it has the focus
/// again when the button is let go; a press after it drags as before.
#[test]
fn losing_the_focus_cancels_a_drag_until_the_next_press() {
    let mut harness = list();
    let from = grip(&harness, 1);
    let to = from + vec2(0.0, 2.0 * PITCH);
    harness.hover_at(from);
    harness.run();
    press(&mut harness, from, PointerButton::Primary, true);
    harness.event(Event::PointerMoved(to));
    harness.run();
    harness.input_mut().focused = false;
    harness.event(Event::WindowFocused(false));
    harness.run();
    harness.input_mut().focused = true;
    harness.event(Event::WindowFocused(true));
    harness.run();
    press(&mut harness, to, PointerButton::Primary, false);
    assert_eq!(harness.state().moved, None);
    drag(&mut harness, from, to, PointerButton::Primary);
    assert_eq!(harness.state().moved, Some(3));
}

/// A list scrolled during the drag moves the row under a pointer that stays where it is:
/// the drop counts the scroll.
#[test]
fn a_drag_counts_the_list_scrolled_under_the_pointer() {
    let mut harness = scrolled(2.5 * PITCH);
    let from = grip(&harness, 1);
    harness.hover_at(from);
    harness.run();
    press(&mut harness, from, PointerButton::Primary, true);
    // Past the lift, then still while the list scrolls.
    let held = from + vec2(0.0, LIFT_MOVE);
    harness.event(Event::PointerMoved(held));
    harness.run();
    harness.state_mut().scroll = PITCH;
    harness.run();
    assert!(harness.state().tops[1] < from.y - HIGH / 2.0, "it scrolled");
    press(&mut harness, held, PointerButton::Primary, false);
    assert_eq!(harness.state().moved, Some(2));
}
