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

//! Rotate and perspective's Straighten cursor as the app draws and applies it
//! ([`crate::straighten`]): Rotation as the line sets it from the values shown, one
//! change, and said to screen readers.

use apertrust_engine::session::ControlValue;
use apertrust_tools::messages;
use apertrust_tools::processing::rotate_and_perspective::{ASHIFT, ROTATION, RotateAndPerspective};
use apertrust_ui::i18n::Args;
use apertrust_ui::translator;
use eframe::egui::{self, Rect};

use crate::App;
use crate::cursors::{Cursor, Owner, Press};
use crate::mirror::{PhotoState, pending};
use crate::straighten::{OnPhoto, axes, forget, on_photo, photo_id};
use crate::tool_panel::Change;

/// The Straighten cursor, Rotate and perspective's mode on its Rotation row.
pub(crate) const STRAIGHTEN: Cursor = Cursor {
    owner: Owner::Tool(ASHIFT),
    id: "straighten",
};

impl App {
    /// The Straighten cursor's line over the photo area `area`, the whole photo's
    /// rectangle on the screen `photo`, while it takes the press and the photo takes
    /// edits: as it is let go, Rotation set from the values shown as the line sets it
    /// (`RotateAndPerspective::straighten`), one change, which the margins follow in the
    /// session; and the live region saying it, "Rotation adjusted by 1.20° to 3.40°".
    pub(crate) fn straighten_on_photo(&mut self, ui: &mut egui::Ui, area: Rect, photo: Rect) {
        let picker = self.mirror.pickers.active().is_some();
        let (Press::Mode(STRAIGHTEN), PhotoState::Open(_), true) = (
            self.shell.cursors.mode.press(picker),
            &self.mirror.photo,
            self.mirror.takes_edits(),
        ) else {
            forget(ui.ctx());
            return;
        };
        let Some(state) = (self.mirror.values.tools.iter()).find(|state| state.tool == ASHIFT)
        else {
            return;
        };
        let Some(axes) = state
            .crop_area
            .and_then(|corners| axes(corners, photo.size()))
        else {
            return;
        };
        let values = pending::values(state);
        let words = translator(ui.ctx());
        let mut args = Args::new();
        args.set(
            "cursor",
            words.text(&messages::cursor(ASHIFT, STRAIGHTEN.id)),
        );
        args.set("tool", words.text(&messages::title(ASHIFT)));
        let name = words.text_with("cursor-photo", Some(&args));
        let on = OnPhoto {
            area,
            photo,
            axes,
            name: &name,
        };
        let said_id = photo_id().with("said");
        let set = on_photo(ui, &on).and_then(|line| {
            let to = RotateAndPerspective::straighten(&values, line, axes)?;
            Some((RotateAndPerspective::straightening(line, axes), to))
        });
        if let Some((angle, to)) = set {
            self.change(
                Change::Set {
                    tool: ASHIFT,
                    control: ROTATION,
                    value: ControlValue::Number(to),
                    done: true,
                },
                ui.ctx(),
            );
            let degrees = |value: f32| {
                let mut args = Args::new();
                args.set("value", words.format_number(f64::from(value), 2, false));
                words.text_with("unit-degrees-value", Some(&args))
            };
            let mut args = Args::new();
            args.set("by", degrees(angle));
            args.set("to", degrees(to));
            let said = words.text_with("straighten-applied", Some(&args));
            ui.ctx().data_mut(|d| d.insert_temp(said_id, said));
        }
        let said: String = ui.ctx().data(|d| d.get_temp(said_id)).unwrap_or_default();
        let region = egui::Id::unique("apertrust straightened");
        apertrust_ui::components::announce(ui, region, area.left_top(), &said);
    }
}
