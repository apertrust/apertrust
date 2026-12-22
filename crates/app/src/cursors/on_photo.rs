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

//! An action's cursor on the photo (decision 161, `docs/cursors.md`, On the photo), as
//! Orientation's turns are: its click, a primary press on the photo let go within the
//! pickers' click threshold (decision 105), which runs its action once, a drag past it
//! running nothing and panning a zoomed photo as Select's does; and the pointer over the
//! photo, which carries the cursor's icon as a picker's carries its badge (decision 130),
//! or says it cannot act.

use apertrust_ui::Icon;
use apertrust_ui::overlay::Overlay;
use apertrust_ui::pointer::{self, Badge, Pointer};
use eframe::egui::{self, Pos2, Rect};

use crate::pickers;

/// Where the press under way went down, while it is still a click.
fn press_id() -> egui::Id {
    egui::Id::unique("action cursor press")
}

/// Whether a primary press that went down on `area`, the part of the photo on screen, with
/// nothing that takes a click over it there (`down_on`, the photo's slot's own press), was
/// let go this frame without moving past the click threshold ([`pickers::dragging`]),
/// however long it was held. A drag past it, a touch screen's pinch and a press elsewhere
/// are no click.
pub fn clicked(ui: &egui::Ui, area: Rect, down_on: bool) -> bool {
    let ctx = ui.ctx();
    let mut press: Option<Pos2> = ctx.data(|d| d.get_temp(press_id()));
    let (pressed, released, down, pos, origin, pinching) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.pointer.primary_down(),
            i.pointer.latest_pos(),
            i.pointer.press_origin(),
            i.multi_touch().is_some(),
        )
    });
    // A press whose release this never saw is over.
    if !(down || released) || pinching {
        press = None;
    }
    if let Some(at) = origin
        .or(pos)
        .filter(|&at| pressed && down_on && area.contains(at))
    {
        press = Some(at);
    }
    if let (Some(from), Some(pos)) = (press, pos)
        && pickers::dragging(from, pos)
    {
        press = None;
    }
    let clicked = released && press.is_some();
    if released {
        press = None;
    }
    ctx.data_mut(|d| match press {
        Some(at) => {
            d.insert_temp(press_id(), at);
        }
        None => d.remove::<Pos2>(press_id()),
    });
    clicked
}

/// Lets go of the press under way, so its release clicks nothing: the open photo changed
/// while it was held, and a press on one photo never runs an action on another
/// (`let_go_on_switch`).
pub fn let_go(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Pos2>(press_id()));
}

/// Whether a press that may still be a click is under way ([`clicked`]).
pub fn pressing(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Pos2>(press_id())).is_some()
}

/// The pointer at `pos` over `area`, the part of the photo on screen that `overlay` draws
/// on: the precise pointer with `icon` as its badge, the overlay's badge where the
/// pointer's image cannot carry it, and in Touch mode, `touch`, the overlay's alone, a
/// finger having no pointer to carry it (`docs/gui.md`, Pointers). Where the cursor cannot
/// act, `ready` false, the not-allowed pointer and no badge.
pub fn pointer(
    ctx: &egui::Context,
    overlay: &Overlay,
    icon: Icon,
    pos: Pos2,
    area: Rect,
    ready: bool,
    touch: bool,
) {
    if !ready {
        pointer::request(ctx, Pointer::NotAllowed);
        return;
    }
    let env = pointer::env(ctx);
    let side = env.badge_side(pos, area, ctx.pixels_per_point());
    let badge = (!touch).then_some(Badge { icon, side });
    let shown = pointer::request(ctx, Pointer::Precise { badge });
    if !shown.badge_in_pointer {
        let size = env.fallback_badge(ctx.pixels_per_point());
        overlay.badge(icon, pos, area, size, size);
    }
}
