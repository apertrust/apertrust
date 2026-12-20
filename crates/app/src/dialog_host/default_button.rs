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

//! A dialog's default button pressed by Return (`docs/gui.md`, Content, buttons, focus and
//! keys): the one rule the host holds, so a dialog names its button once
//! ([`Dialog::press_default`]) and reads no Return of its own where no control takes it.

use eframe::egui::{self, Key};

use super::{Asks, Dialog};

/// Presses `dialog`'s default button into `asks` where this frame's Return is no control's:
/// it is there, unused by the content, and no control had the focus as the frame began
/// (`held`), which keeps it, but for a field that gives it up (`typing`,
/// [`Asks::gives_return`]). An open list has taken its Return before the dialog sees the
/// frame. A dialog with no default button, or whose button is disabled, leaves the key
/// unread.
pub(super) fn press(
    ctx: &egui::Context,
    dialog: &mut dyn Dialog,
    (held, typing): (bool, bool),
    asks: &mut Asks,
) {
    let returned = ctx.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.any());
    if returned
        && (!held || typing && asks.gives_return)
        && let Some(default) = dialog.press_default(ctx)
    {
        ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        asks.close |= default.close;
        asks.outputs.extend(default.outputs);
    }
}
