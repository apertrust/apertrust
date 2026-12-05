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

//! An Adjust photo mode on the photo (decision 124; `docs/cursors.md`, Photo modes): a
//! press on the photo, or the Viewer round it, sent as the gestures its declaration takes,
//! `PhotoModeCommand::Gesture`, which the session applies through its tool. The app runs
//! no code of the tool's: what a press does is the declaration's
//! ([`AdjustDef::takes`]).
//!
//! - **A drag,** past the picker's 6 points ([`pickers::dragging`]), is sent at each move,
//!   `done: false`, from the press to the pointer, and once more at its release, `done:
//!   true`; a press let go within them sends nothing.
//! - **The secondary press** is the right press, Control and the press on the Mac, and in
//!   Touch mode a finger's long press then a drag (decision 94), sent with `secondary`;
//!   while the photo mode takes one the photo's menu does not open (decision 91), since
//!   its press is this area's. A line it draws ([`AdjustDef::draws_line`]) shorter than
//!   [`LEAST_LINE`] on the screen is let go as a drag of no length, changing nothing.
//! - **A pinch, or A held,** ends a drag where it was, as it ends a picker's.

use apertrust_engine::session::on_photo::{LEAST_LINE, PhotoGesture};
use apertrust_tools::AdjustDef;
use apertrust_ui::Mode;
use apertrust_ui::touch::{self, Secondary};
use eframe::egui::{self, CursorIcon, PointerButton, Pos2, Rect, Response, Sense};

use crate::pickers;

/// Whether `adjust` takes a drag of the press, the secondary one where `secondary` says.
pub fn takes(adjust: &AdjustDef, secondary: bool) -> bool {
    adjust.takes(&PhotoGesture::Drag {
        from: [0.0; 2],
        to: [0.0; 2],
        secondary,
    })
}

/// Whether `adjust` takes any press on the photo, which then is its.
pub fn takes_any(adjust: &AdjustDef) -> bool {
    takes(adjust, false) || takes(adjust, true)
}

/// The id of the area that takes the photo mode's presses.
pub fn id() -> egui::Id {
    egui::Id::unique("adjust on the photo")
}

/// Where a press under way is kept between frames.
fn press_key() -> egui::Id {
    id().with("press")
}

/// Forgets a press under way, as the open photo changes, so its drag never reaches the
/// next photo (`let_go_on_switch`).
pub fn let_go(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Press>(press_key()));
}

/// The area that takes the Adjust photo mode's presses: the Viewer's `slot`, the photo and
/// round it, registered under what is drawn over the photo after it, the caption among it.
/// While A held pans (`panning`) it takes none, the pan having the drag. Clicks and drags
/// alone, no focus, as the Viewer's background: it is no stop of its own (#1056).
pub fn press_area(ui: &mut egui::Ui, slot: Rect, panning: bool) -> Response {
    let sense = if panning {
        Sense::hover()
    } else {
        Sense::CLICK | Sense::DRAG
    };
    ui.interact(slot, id(), sense)
}

/// The Adjust photo mode on, as its presses read it.
pub struct Adjusting {
    pub adjust: &'static AdjustDef,
    /// The whole photo's rectangle on the screen, at the zoom: a gesture's points are 0 to
    /// 1 across it, past them over the Viewer round it.
    pub photo: Rect,
    /// A held: the pan takes the pointer.
    pub panning: bool,
}

/// A press on the area, between its press and its release.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    /// Where it went down, on the screen.
    origin: Pos2,
    /// Where it went down on the photo, mapped once: a drag's steps may change the photo's
    /// extent and so its rectangle, and the session knows a step's drag by this point.
    from: [f32; 2],
    /// The button held: the primary for Control and the press on the Mac, and for a
    /// finger.
    button: PointerButton,
    secondary: bool,
    /// Where the drag was sent to last, once past the click's 6 points.
    last: Option<Pos2>,
}

/// The gestures the presses on `response`, the area [`press_area`] registered, made this
/// frame, each with whether it is done, in order.
pub fn gestures(ui: &egui::Ui, response: &Response, on: &Adjusting) -> Vec<(PhotoGesture, bool)> {
    let ctx = ui.ctx();
    let key = press_key();
    let mut press: Option<Press> = ctx.data(|d| d.get_temp(key));
    let (pos, origin, modifiers, primary, secondary) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.press_origin(),
            i.modifiers,
            i.pointer.button_pressed(PointerButton::Primary),
            i.pointer.button_pressed(PointerButton::Secondary),
        )
    });
    let touch = apertrust_ui::mode(ctx) == Mode::Touch;
    // A pinch zooms and A held pans: a drag under way ends where it was.
    let pinching = on.panning || ui.input(|i| i.multi_touch().is_some());
    let held = |button| ui.input(|i| i.pointer.button_down(button));
    let let_go = |button| ui.input(|i| i.pointer.button_released(button));
    // A press whose release this never saw, as the photo mode turned off under it, is over.
    press = press.filter(|p| held(p.button) || let_go(p.button));
    let released = press.is_some_and(|p| let_go(p.button) || pinching);
    // A press on the area, not on what is drawn over it: a secondary one where the photo
    // mode takes it, a primary one where it takes that, or in Touch mode where a long press
    // may yet make it secondary.
    if press.is_none()
        && !pinching
        && (primary || secondary)
        && response.hovered()
        && let Some(origin) = origin.or(pos)
    {
        let mac = ctx.os() == egui::os::OperatingSystem::Mac;
        let button = if secondary {
            PointerButton::Secondary
        } else {
            PointerButton::Primary
        };
        let secondary = secondary || pickers::mac_right_click(modifiers, mac);
        let taken = takes(on.adjust, secondary) || (touch && takes(on.adjust, true));
        press = taken.then_some(Press {
            origin,
            from: crate::viewer::photo_point(on.photo, origin),
            button,
            secondary,
            last: None,
        });
    }
    // In Touch mode a finger held still is the secondary press, the right-click's.
    if touch
        && response.long_touched()
        && let Some(p) = press.as_mut()
        && p.last.is_none()
        && takes(on.adjust, true)
    {
        p.secondary = true;
        touch::take(ctx, Secondary::Own);
    }
    let at = |pos: Pos2| crate::viewer::photo_point(on.photo, pos);
    let drag = |p: &Press, to: [f32; 2]| PhotoGesture::Drag {
        from: p.from,
        to,
        secondary: p.secondary,
    };
    let mut sent = Vec::new();
    if let Some(p) = press
        && released
    {
        press = None;
        let to = pos.filter(|_| !pinching).or(p.last).unwrap_or(p.origin);
        let dragged = p.last.is_some() || pickers::dragging(p.origin, to);
        // A line too short to straighten changes nothing.
        let short = on.adjust.draws_line(p.secondary) && p.origin.distance(to) < LEAST_LINE;
        let to = if short { p.from } else { at(to) };
        if dragged && takes(on.adjust, p.secondary) {
            sent.push((drag(&p, to), true));
        }
    } else if let (Some(p), Some(pos)) = (press.as_mut(), pos)
        && (p.last.is_some() || pickers::dragging(p.origin, pos))
        && p.last != Some(pos)
    {
        if takes(on.adjust, p.secondary) {
            sent.push((drag(p, at(pos)), false));
            p.last = Some(pos);
        } else {
            // A finger's primary drag the photo mode does not take.
            press = None;
        }
    }
    // The crosshair while a line is drawn, as darktable's.
    if press.is_some_and(|p| p.last.is_some() && on.adjust.draws_line(p.secondary)) {
        ctx.set_cursor_icon(CursorIcon::Crosshair);
    }
    ctx.data_mut(|d| match press {
        Some(p) => {
            d.insert_temp(key, p);
        }
        None => d.remove::<Press>(key),
    });
    sent
}
