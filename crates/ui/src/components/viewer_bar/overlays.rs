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

//! The viewer bar's Overlays button (decision 133; `docs/gui.md`, Overlays): a split button,
//! a face that shows or hides every overlay and a chevron after it that opens the list of
//! them. The bar knows nothing of which overlays there are: the app gives the list's
//! entries as data, each an action it runs, and decides what the face's click does.

use egui::{Rect, Role, Sense, Ui, WidgetInfo, vec2};

use super::ViewerBarAction;
use crate::Tip as _;
use crate::components::cursor_well::paint_chevron;
use crate::components::plate::{Touch, undimmed_painter};
use crate::components::{IconButton, pull_down};
use crate::popup::{self, Entry};
use crate::{Icon, theme, tr};

/// How far short of the face's end its icon stands, in points. The eye's corner marks lie 2
/// points inside its box, so its lit pixels end 4 points from the chevron's glyph, as the
/// Toolbar's Clipping button's, where the well's icon at the end would leave 3.5.
const ICON_INSET: f32 = 0.5;

/// The Overlays button's state and list (decision 133).
#[derive(Clone, Debug, Default)]
pub struct Overlays {
    /// Whether any overlay shows: the face is then on.
    on: bool,
    /// Whether a photo is live; the face and the chevron are enabled together.
    enabled: bool,
    entries: Vec<Entry>,
    ids: Vec<&'static str>,
    /// Whether the list opens as the button is drawn.
    open: bool,
}

impl Overlays {
    /// A button `on` while any overlay shows, `enabled` while a photo is live, its list
    /// empty until [`Self::list`] gives it one.
    pub fn new(on: bool, enabled: bool) -> Self {
        Overlays {
            on,
            enabled,
            entries: Vec::new(),
            ids: Vec::new(),
            open: false,
        }
    }

    /// Opens the list as the button is drawn, as the chevron does: for the app, where a
    /// click on the face found no overlay to hide or bring back. Does nothing while the
    /// button is disabled or the list is open.
    pub fn open_list(mut self) -> Self {
        self.open = true;
        self
    }

    /// The list the chevron opens: `entries`, translated, each overlay an item with its
    /// settings under it indented; choosing one of `ids`, the ids of the items it holds at
    /// any level, is reported as [`ViewerBarAction::OverlaysItem`].
    pub fn list(mut self, entries: Vec<Entry>, ids: Vec<&'static str>) -> Self {
        self.entries = entries;
        self.ids = ids;
        self
    }

    /// Draws the face and the chevron against it. Returns the face's click, or the list's
    /// choice.
    pub(super) fn show(&self, ui: &mut Ui) -> Option<ViewerBarAction> {
        let ctx = ui.ctx().clone();
        let t = theme(&ctx);
        let name = tr(&ctx, "photo-overlays");
        let tip = tr(&ctx, "photo-overlays-tip");
        let options = tr(&ctx, "photo-overlays-options");
        let mut action = None;
        let side = t.sizes.bar_button;
        // Face and chevron stand against each other, the face `cursor_face` wide as the
        // cursors' well's, its icon toward its end ([`ICON_INSET`]).
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let face = IconButton::new(Icon::Overlays, &name)
                .tip(&tip)
                .toggled(self.on)
                .enabled(self.enabled)
                .size(side)
                .width(t.sizes.cursor_face)
                .beside_chevron(ICON_INSET)
                .show(ui);
            // What a click does, to screen readers: the name says what it is.
            ctx.accesskit_node_builder(face.id, |node| node.set_description(tip.clone()));
            if face.clicked() {
                action = Some(ViewerBarAction::Overlays);
            }
            let (rect, response) = ui.allocate_exact_size(
                vec2(t.sizes.cursor_chevron, side),
                if self.enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let id = popup::button_menu(response.id);
            if !self.enabled {
                popup::close(&ctx, id);
            }
            // A press on the face while the list is open closes it, as a press elsewhere
            // does: the list hangs from the whole button, which holds the face's press.
            let press = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()));
            if let Some(Some(at)) = press
                && face.rect.contains(at)
            {
                popup::dismiss(&ctx, id);
            }
            let mut anchor = response.clone();
            anchor.rect = Rect::from_min_max(face.rect.min, rect.max);
            if self.open && self.enabled && !popup::is_open(&ctx, id) {
                let request =
                    popup::Request::pull_down(anchor.rect, &options, self.entries.clone());
                popup::open(&ctx, id, request.opened_by(response.id));
            }
            let chosen = pull_down(ui, &anchor, &options, || self.entries.clone());
            let open = popup::is_open(&ctx, id);
            if ui.is_rect_visible(rect) {
                let touch = Touch::of(&ctx, &response, self.enabled, None);
                paint_chevron(
                    &undimmed_painter(ui),
                    rect,
                    face.rect.center().y,
                    touch,
                    open,
                    &t,
                );
            }
            response.widget_info(|| WidgetInfo::labeled(Role::Button, self.enabled, &options));
            response.tip(&options).disabled_tip(&options);
            if let Some(chosen) = chosen
                && let Some(id) = self.ids.iter().copied().find(|id| *id == chosen)
            {
                action = Some(ViewerBarAction::OverlaysItem(id));
            }
        });
        action
    }
}
