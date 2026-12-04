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

//! Rotate and perspective's crop area as the app draws and moves it
//! ([`crate::crop_area`]): from the values it shows, each move sent as the four margins.

use apertrust_engine::session::{Command, ControlValue};
use apertrust_tools::processing::rotate_and_perspective::{ASHIFT, MARGINS, RotateAndPerspective};
use apertrust_tools::{Controls, ProcessingTool, messages};
use apertrust_ui::translator;
use eframe::egui::{self, Rect};

use crate::App;
use crate::crop_area::{Asked, Map, OnPhoto, forget, on_photo, photo_id};
use crate::cursors::Press;
use crate::mirror::{PhotoState, pending};
use crate::tool_panel::Change;

impl App {
    /// Rotate and perspective's crop area over the photo area `area`, the whole photo's
    /// rectangle on the screen `photo`, while the tool is on and shown on the photo, and
    /// what its pointer and keys send.
    pub(crate) fn crop_area_on_photo(&mut self, ui: &mut egui::Ui, area: Rect, photo: Rect) {
        let PhotoState::Open(open) = &self.mirror.photo else {
            return self.give_up_crop_drag(ui.ctx());
        };
        let image = open.image.clone();
        let Some(state) = (self.mirror.values.tools.iter()).find(|state| state.tool == ASHIFT)
        else {
            return self.give_up_crop_drag(ui.ctx());
        };
        let values = pending::values(state);
        let (Some(corners), true, Some(ASHIFT), Some(edges)) = (
            state.crop_area,
            state.enabled,
            self.shell.on_photo(),
            RotateAndPerspective.crop_area(&values),
        ) else {
            return self.give_up_crop_drag(ui.ctx());
        };
        // The map the session last reported, held through a move until it reports the
        // move's margins, which the corners then follow.
        let held_id = photo_id().with("held");
        let held: Option<(Map, u64)> = ui.ctx().data(|d| d.get_temp(held_id));
        let held = held.filter(|(_, until)| self.mirror.values.through < *until);
        let Some(map) = held.map(|(map, _)| map).or_else(|| Map::of(corners, edges)) else {
            return self.give_up_crop_drag(ui.ctx());
        };
        let words = translator(ui.ctx());
        let tool = words.text(&messages::title(ASHIFT));
        let picker = self.mirror.pickers.active().is_some();
        let selects = matches!(self.shell.cursors.mode.press(picker), Press::Select);
        let on = OnPhoto {
            area,
            photo,
            map,
            edges,
            moves: RotateAndPerspective::crop_moves(&values)
                && selects
                && self.mirror.takes_edits(),
            tool: &tool,
        };
        if !on.moves {
            self.give_up_crop_drag(ui.ctx());
        }
        let asked = on_photo(ui, &on);
        let mut last = None;
        for ask in asked {
            match ask {
                Asked::Move { centre, done } => {
                    let Some(writes) = RotateAndPerspective::crop_at(&values, &image, centre)
                        .or_else(|| done.then(|| margins(&values)))
                    else {
                        continue;
                    };
                    for (n, id) in MARGINS.iter().enumerate() {
                        let value = writes.get(id).cloned().unwrap_or(ControlValue::Number(0.0));
                        let change = Change::Set {
                            tool: ASHIFT,
                            control: id,
                            value,
                            done: done && n + 1 == MARGINS.len(),
                        };
                        last = self.send_change(change).or(last);
                    }
                }
                Asked::Cancel => {
                    let number = self.send_edit(Command::CancelGesture {
                        tool: ASHIFT.to_owned(),
                    });
                    last = Some(number);
                }
            }
        }
        if let Some(number) = last {
            ui.ctx().data_mut(|d| d.insert_temp(held_id, (map, number)));
        }
    }

    /// Gives up a drag of the crop area under way as the area stops moving, Select's
    /// press lost to A held or another cursor, or the area no longer drawn: the session
    /// puts back a drag that had moved it (`Command::CancelGesture`), and its release
    /// completes nothing.
    pub(crate) fn give_up_crop_drag(&mut self, ctx: &egui::Context) {
        if forget(ctx) {
            self.send_edit(Command::CancelGesture {
                tool: ASHIFT.to_owned(),
            });
        }
    }
}

/// The margins `values` hold, as the four controls.
fn margins(values: &Controls) -> Controls {
    let mut margins = Controls::new();
    for id in MARGINS {
        margins.set(id, ControlValue::Number(values.number(id)));
    }
    margins
}
