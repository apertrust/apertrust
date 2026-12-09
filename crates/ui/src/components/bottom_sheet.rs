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

//! A bottom sheet's grab handle (decision 94; `docs/gui.md`, Touch mode's layout): the
//! Tools panel under the photo in Touch mode's portrait, the window's width, rests at one
//! of three heights, [`SheetRest`], and its handle moves it between them, as the Tools
//! panel's edge resizes it beside the photo.

use egui::accesskit::{Action, Orientation};
use egui::{Context, EventFilter, Id, Key, Rect, Response, Role, Sense, Stroke, Ui};
use egui::{WidgetInfo, vec2};

use super::{focus_ring, keep_keys};
use crate::pointer::{self, Pointer, Resize};
use crate::{Theme, theme, tr};

/// Where a bottom sheet rests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetRest {
    /// Down to its handle and what lies under it, the Tools panel's tab bar.
    Collapsed,
    /// Half the window high, where it rests at first.
    #[default]
    Half,
    /// Up to the Toolbar, over the photo.
    Full,
}

impl SheetRest {
    /// The rest above this one, Full staying.
    pub fn taller(self) -> SheetRest {
        match self {
            SheetRest::Collapsed => SheetRest::Half,
            SheetRest::Half | SheetRest::Full => SheetRest::Full,
        }
    }

    /// The rest below this one, Collapsed staying.
    pub fn shorter(self) -> SheetRest {
        match self {
            SheetRest::Full => SheetRest::Half,
            SheetRest::Half | SheetRest::Collapsed => SheetRest::Collapsed,
        }
    }

    /// Its words for screen readers, the handle's value.
    fn message(self) -> &'static str {
        match self {
            SheetRest::Collapsed => "bottom-sheet-collapsed",
            SheetRest::Half => "bottom-sheet-half",
            SheetRest::Full => "bottom-sheet-full",
        }
    }
}

/// A bottom sheet's height at each rest, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetHeights {
    collapsed: f32,
    half: f32,
    full: f32,
}

impl SheetHeights {
    /// `collapsed`, `half` and `full` points high, each at least the one before it.
    pub fn new(collapsed: f32, half: f32, full: f32) -> Self {
        let half = half.max(collapsed);
        SheetHeights {
            collapsed,
            half,
            full: full.max(half),
        }
    }

    /// The height at `rest`.
    pub fn of(&self, rest: SheetRest) -> f32 {
        match rest {
            SheetRest::Collapsed => self.collapsed,
            SheetRest::Half => self.half,
            SheetRest::Full => self.full,
        }
    }

    /// The rest nearest `height`, the lower where two are as near.
    pub fn nearest(&self, height: f32) -> SheetRest {
        [SheetRest::Collapsed, SheetRest::Half, SheetRest::Full]
            .into_iter()
            .min_by(|a, b| {
                let away = |rest| (self.of(rest) - height).abs();
                away(*a).total_cmp(&away(*b))
            })
            .unwrap_or_default()
    }

    /// `height` within the lowest and the highest.
    fn within(&self, height: f32) -> f32 {
        height.clamp(self.collapsed, self.full)
    }
}

/// A bottom sheet's handle: a strip across the sheet's top, [`SheetHandle::strip`] high,
/// with a grip in its middle (`sizes.grip_width` × `grip_height`), the separator between
/// the sheet and the photo along its top. The grip and the separator brighten, `border`
/// to `text_secondary` and `separator` to `border`, while the pointer is over the strip,
/// drags it or it has focus.
///
/// - **The pointer or a finger**: dragged, the sheet follows it between its lowest and
///   highest rests, the point taken hold of staying under it, and on letting go it rests
///   at the height nearest. The same drag on what lies under the strip, the Tools panel's
///   tab bar, moves it too, the tabs keeping their clicks. The row-resize cursor shows over
///   the strip. A drag leaves the focus where it was.
/// - **The keyboard**: it takes focus with Tab, with a focus ring. Then ↑ raises the sheet
///   to the next rest and ↓ lowers it.
/// - **Screen readers** find a splitter, named as the caller says, whose value is the rest
///   in words ("Half height"), its height in points beside, and which they step a rest at
///   a time.
///
/// It is made before the sheet is laid out, so that [`SheetHandle::height`] gives the
/// height a drag asks for this frame and the sheet follows the pointer without a frame's
/// delay, and shown first in the sheet, so its drag under the strip lies under what is
/// drawn there.
pub struct SheetHandle<'a> {
    id: Id,
    /// Translated, for screen readers.
    name: &'a str,
    rest: SheetRest,
    heights: SheetHeights,
}

impl<'a> SheetHandle<'a> {
    /// The handle of a sheet resting at `rest`, at `heights`; `name` is what screen
    /// readers call it ("Tools panel height"), translated.
    pub fn new(name: &'a str, rest: SheetRest, heights: SheetHeights) -> Self {
        SheetHandle {
            id: Id::unique(("apertrust-ui sheet handle", name)),
            name,
            rest,
            heights,
        }
    }

    /// The strip's height: a target high, a control's in Standard.
    pub fn strip(t: &Theme) -> f32 {
        t.sizes.target_of(t.sizes.control)
    }

    /// The height to lay the sheet out at this frame: its rest's, or where a drag of the
    /// handle has taken it.
    pub fn height(&self, ctx: &Context) -> f32 {
        [self.id, self.under_id()]
            .into_iter()
            .filter_map(|id| ctx.read_response(id))
            .find_map(|response| self.dragged(ctx, &response))
            .unwrap_or_else(|| self.heights.of(self.rest))
    }

    /// Draws the handle across the top of `ui`, the sheet laid out at
    /// [`SheetHandle::height`], with a drag under the `under` points below it, and reports
    /// the rest the user moved it to. Shown before what the sheet holds.
    pub fn show(&self, ui: &mut Ui, under: f32) -> Option<SheetRest> {
        let t = theme(ui.ctx());
        let (_, strip) = ui.allocate_space(vec2(ui.available_width(), Self::strip(&t)));
        let below = Rect::from_min_size(strip.left_bottom(), vec2(strip.width(), under));
        // A drag alone, no focus nor node of its own, under what is drawn there next.
        let lower = ui.interact(below, self.under_id(), Sense::DRAG);
        let response = ui.interact(strip, self.id, Sense::click_and_drag());

        // What the pointer, the keys and screen readers ask for, in that order.
        let drags = [&response, &lower];
        let dragged = drags.iter().find_map(|r| self.dragged(ui.ctx(), r));
        let mut rest = self.rest;
        if let Some(height) = dragged
            && drags.iter().any(|r| r.drag_stopped())
        {
            rest = self.heights.nearest(height);
        }
        if response.has_focus() {
            keep_keys(
                ui.ctx(),
                self.id,
                EventFilter {
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
            ui.input(|i| {
                if i.key_pressed(Key::ArrowUp) {
                    rest = rest.taller();
                }
                if i.key_pressed(Key::ArrowDown) {
                    rest = rest.shorter();
                }
            });
        }
        let (up, down) = ui.input(|i| {
            (
                i.num_accesskit_action_requests(self.id, Action::Increment),
                i.num_accesskit_action_requests(self.id, Action::Decrement),
            )
        });
        rest = (0..up).fold(rest, |rest, _| rest.taller());
        rest = (0..down).fold(rest, |rest, _| rest.shorter());

        let active = response.hovered() || response.dragged() || lower.dragged();
        if active {
            pointer::request(ui.ctx(), Pointer::Resize(Resize::Row));
        }
        let lit = active || response.has_focus();
        let (line, grip) = if lit {
            (t.colors.border, t.colors.text_secondary)
        } else {
            (t.colors.separator, t.colors.border)
        };
        let painter = ui.painter();
        painter.hline(
            strip.x_range(),
            strip.top() + t.shape.separator_width / 2.0,
            Stroke::new(t.shape.separator_width, line),
        );
        let (width, height) = (t.sizes.grip_width, t.sizes.grip_height);
        let bar = Rect::from_center_size(strip.center(), vec2(width, height));
        painter.rect_filled(bar, height / 2.0, grip);
        if response.has_focus() {
            focus_ring(painter, strip.shrink(2.0), &t);
        }

        // For screen readers: a splitter between the photo and the sheet, its value the
        // rest this frame leaves it at, or a drag would.
        let height = dragged.unwrap_or_else(|| self.heights.of(rest));
        let said = dragged.map_or(rest, |height| self.heights.nearest(height));
        let words = tr(ui.ctx(), said.message());
        let name = self.name;
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::Splitter, true, name);
            info.value = Some(f64::from(height));
            info.current_text_value = Some(words.clone());
            info
        });
        let heights = self.heights;
        ui.ctx().accesskit_node_builder(self.id, |node| {
            // A splitter's orientation is its line's.
            node.set_orientation(Orientation::Horizontal);
            node.set_min_numeric_value(f64::from(heights.collapsed));
            node.set_max_numeric_value(f64::from(heights.full));
            if rest != SheetRest::Full {
                node.add_action(Action::Increment);
            }
            if rest != SheetRest::Collapsed {
                node.add_action(Action::Decrement);
            }
        });

        let moved = (rest != self.rest).then_some(rest);
        if moved.is_some() {
            ui.ctx().request_repaint();
        }
        moved
    }

    /// The drag's own id under the strip.
    fn under_id(&self) -> Id {
        self.id.with("under")
    }

    /// The height a drag of the handle asks for: the height it started at, moved as far as
    /// the pointer since the press, in whole points between the lowest and highest rests.
    /// Where the pointer took hold stays under it.
    fn dragged(&self, ctx: &Context, response: &Response) -> Option<f32> {
        if !(response.dragged() || response.drag_stopped()) {
            return None;
        }
        let pointer = response.interact_pointer_pos()?.y;
        // The height plus the press's place, kept from the drag's start, since the press
        // origin goes with the release. The sheet grows as the pointer goes up.
        let anchor = if response.drag_started() {
            let origin = ctx.input(|i| i.pointer.press_origin())?.y;
            let anchor = self.heights.of(self.rest) + origin;
            ctx.data_mut(|d| d.insert_temp(self.id, anchor));
            anchor
        } else {
            ctx.data(|d| d.get_temp::<f32>(self.id))?
        };
        Some(self.heights.within((anchor - pointer).round()))
    }
}
