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

//! The hover state a widget reads from a rectangle, `components::under_pointer`: the
//! pointer over it, and no other control dragged (`docs/gui.md`, Components).

use apertrust_ui::Theme;
use apertrust_ui::components::under_pointer;
use egui::{Id, Rect, Sense, pos2, vec2};
use egui_kittest::Harness;

/// What `under_pointer` said this frame of the control dragged and of a row beside it.
#[derive(Default)]
struct Under {
    dragged: bool,
    row: bool,
}

const DRAGGED: Rect = Rect::from_min_max(pos2(10.0, 10.0), pos2(110.0, 30.0));
const ROW: Rect = Rect::from_min_max(pos2(10.0, 50.0), pos2(110.0, 70.0));

fn harness() -> Harness<'static, Under> {
    apertrust_ui::testing::harness()
        .with_size(vec2(120.0, 80.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, under: &mut Under| {
                let id = Id::unique("dragged");
                ui.interact(DRAGGED, id, Sense::click_and_drag());
                under.dragged = under_pointer(ui, DRAGGED, Some(id));
                under.row = under_pointer(ui, ROW, None);
            },
            Under::default(),
        )
}

/// A row the pointer passes over while another control is dragged is not under it, and
/// is again once the drag ends; the control dragged stays under it.
#[test]
fn a_drag_passing_over_a_row_leaves_it_unhovered() {
    let mut harness = harness();
    harness.hover_at(ROW.center());
    harness.run();
    assert!(harness.state().row);

    harness.hover_at(DRAGGED.center());
    harness.run();
    assert!(harness.state().dragged);
    harness.drag_at(DRAGGED.center());
    harness.run();
    harness.hover_at(DRAGGED.center() + vec2(20.0, 0.0));
    harness.run();
    assert!(harness.state().dragged);
    harness.hover_at(ROW.center());
    harness.run();
    assert!(!harness.state().row);

    harness.drop_at(ROW.center());
    harness.run();
    // The release takes the pointer away; it comes back where it was let go.
    harness.hover_at(ROW.center());
    harness.run();
    assert!(harness.state().row);
}
