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

//! The Browser's far side while Grid is on, which a drag back ends it by (`docs/gui.md`,
//! Grid): the way back from the edge's way across the Viewer
//! ([`BrowserEdge`](super::BrowserEdge)).

use egui::{Id, Rect, Sense, Ui};

use super::browser::{BrowserPosition, SCROLL_BAR};
use super::browser_edge::across;
use crate::pointer::{self, Pointer, Resize};

/// How deep the zone that takes the pointer is, in points: the margin the grid leaves
/// round its cells.
const ZONE: f32 = 8.0;

/// The side of the Browser covering the Viewer that lies farthest from where its edge was,
/// the room's top with the Browser at the bottom, its right side with the Browser at the
/// left, its left side with the Browser at the right. It draws nothing, and shows the resize cursor over it.
///
/// Dragged back from it past the line where the edge's drag turned Grid on, it asks for
/// Grid to end, so the one gesture goes both ways; the Browser's size is the drag's to
/// leave alone. Shown after the Browser, whose list would take the drag. The zone is the
/// grid's margin on that side, so no cell lies under it; at the left, where the far side is
/// the one the scroll bar's lane runs along, it is the margin beside the lane, which keeps
/// the scroll bar's drag. The browser bar's buttons at the top, where the bar is, still get
/// their clicks, a zone that only senses a drag lying over them.
pub struct GridFarSide {
    position: BrowserPosition,
}

impl GridFarSide {
    /// The far side of a Browser at `position`.
    pub fn new(position: BrowserPosition) -> Self {
        GridFarSide { position }
    }

    /// Takes the drag over `cover`, the room the Browser covers, and reports whether Grid
    /// should end: the pointer, pressed at the far side, has come back across the Viewer's
    /// least.
    pub fn show(self, ui: &mut Ui, cover: Rect) -> bool {
        let zone = match self.position {
            BrowserPosition::Bottom => cover.with_max_y(cover.top() + ZONE),
            BrowserPosition::Left => cover
                .with_min_x(cover.right() - SCROLL_BAR - ZONE)
                .with_max_x(cover.right() - SCROLL_BAR),
            BrowserPosition::Right => cover.with_max_x(cover.left() + ZONE),
        };
        let response = ui.interact(
            zone,
            Id::unique("apertrust-ui grid far side"),
            Sense::drag(),
        );
        if response.hovered() || response.dragged() {
            let resize = if self.position.is_column() {
                Resize::Column
            } else {
                Resize::Row
            };
            pointer::request(ui.ctx(), Pointer::Resize(resize));
        }
        let pointer = response.interact_pointer_pos();
        let back = pointer.is_some_and(|pointer| !across(self.position, cover, pointer));
        (response.dragged() || response.drag_stopped()) && back
    }
}
