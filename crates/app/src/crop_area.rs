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

//! Rotate and perspective's crop area on the photo (decision 124;
//! `docs/tools/rotate-and-perspective.md`, On the photo), while the tool is on and its Show
//! on photo is: drawn where the session puts it (`ToolState::crop_area`), the photo outside
//! it darkened, as darktable's `gui_post_expose` draws it, and in Original format moved
//! with the pointer and the keys, darktable's `crop_adjust`
//! (`RotateAndPerspective::crop_at`, which [`crate::app`] calls).
//!
//! - **The pointer,** with the Select cursor: a press inside the area takes it, its centre
//!   then following the pointer, each move the four margins sent `done: false` and the
//!   release `done: true`, one history step; Esc gives the drag up
//!   (`Command::CancelGesture`), as do A held, another cursor and the area hidden
//!   ([`forget`]). The move pointer shows over the area and while it moves.
//! - **Keys,** while its node has the focus, which Tab gives it: the arrows move it a
//!   screen pixel, Shift ten, each a completed change.
//! - **To screen readers** a group named "Crop area, Rotate and perspective", its value
//!   its edges in percent of the tool's output.

use apertrust_ui::components::keep_keys;
use apertrust_ui::i18n::Args;
use apertrust_ui::overlay::{Overlay, Weight};
use apertrust_ui::translator;
use eframe::egui::{
    self, CursorIcon, Key, Modifiers, Pos2, Rect, Vec2, WidgetInfo, accesskit::Role, vec2,
};

/// The map from the tool's output, fractions across and down, to the frame's: what its
/// geometries after the tool make of it, a turn, a mirror or a crop, so its output's axes
/// stay straight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map {
    origin: Vec2,
    across: Vec2,
    down: Vec2,
}

impl Map {
    /// The map the crop area's `corners` in the frame give for its `edges` in the output,
    /// left, top, right and bottom, as the session reports them together; `None` for an
    /// area with no width or height.
    pub fn of(corners: [[f32; 2]; 4], [left, top, right, bottom]: [f32; 4]) -> Option<Map> {
        if right - left <= 0.0 || bottom - top <= 0.0 {
            return None;
        }
        let [c0, c1, _, c3] = corners.map(|[x, y]| vec2(x, y));
        let across = (c3 - c0) / (right - left);
        let down = (c1 - c0) / (bottom - top);
        let origin = c0 - across * left - down * top;
        Some(Map {
            origin,
            across,
            down,
        })
    }

    /// The corners of the area with `edges`, in the frame, as `ToolState::crop_area`
    /// orders them.
    pub fn corners(&self, [left, top, right, bottom]: [f32; 4]) -> [Pos2; 4] {
        [(left, top), (left, bottom), (right, bottom), (right, top)]
            .map(|(x, y)| (self.origin + self.across * x + self.down * y).to_pos2())
    }

    /// The move in the output that moves a point by `moved` in the frame; `None` where the
    /// axes span no plane.
    fn back(&self, moved: Vec2) -> Option<Vec2> {
        let (a, d) = (self.across, self.down);
        let det = a.x * d.y - a.y * d.x;
        if det == 0.0 {
            return None;
        }
        Some(vec2(
            (moved.x * d.y - moved.y * d.x) / det,
            (a.x * moved.y - a.y * moved.x) / det,
        ))
    }
}

/// What the pointer and the keys ask of the crop area this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Asked {
    /// Its centre moved to `centre`, fractions of the tool's output; `done` on a move's
    /// last change, the release or a key's.
    Move { centre: [f32; 2], done: bool },
    /// The drag under way given up, the area back where it was.
    Cancel,
}

/// The crop area as the Viewer shows it this frame.
pub struct OnPhoto<'a> {
    /// The photo area on screen, the part of the photo shown.
    pub area: Rect,
    /// The whole photo's rectangle on screen.
    pub photo: Rect,
    /// The map from the tool's output to the frame.
    pub map: Map,
    /// Its edges, left, top, right and bottom, fractions of the tool's output, as the
    /// values shown hold them.
    pub edges: [f32; 4],
    /// Whether it moves: in Original format, the photo taking edits, with the Select
    /// cursor's press.
    pub moves: bool,
    /// The tool's name, for screen readers.
    pub tool: &'a str,
}

/// A press that took the area: where it went down, the centre then, and whether Esc gave it
/// up, the rest of it then ignored until the release.
#[derive(Clone, Copy, Debug)]
struct Drag {
    origin: Pos2,
    centre: Vec2,
    last: Option<[f32; 2]>,
    cancelled: bool,
}

/// The crop area's node on the photo.
pub fn photo_id() -> egui::Id {
    egui::Id::unique("crop area on the photo")
}

/// Forgets a drag under way, as the area stops moving: A held, another cursor chosen, or
/// the area no longer drawn, while it was dragged. Whether it had moved the area, which
/// the session then puts back.
pub fn forget(ctx: &egui::Context) -> bool {
    let id = photo_id().with("drag");
    let drag: Option<Drag> = ctx.data_mut(|d| {
        let drag = d.get_temp(id);
        d.remove::<Drag>(id);
        drag
    });
    drag.is_some_and(|drag| drag.last.is_some() && !drag.cancelled)
}

/// Draws the crop area `on` describes and returns what the pointer and the keys ask of it.
pub fn on_photo(ui: &mut egui::Ui, on: &OnPhoto) -> Vec<Asked> {
    let ctx = ui.ctx().clone();
    let id = photo_id();
    let to_screen = |at: Pos2| on.photo.min + at.to_vec2() * on.photo.size();
    let corners = on.map.corners(on.edges);
    let screen = corners.map(to_screen);
    // A drag alone, so a click and a right-click on the photo stay the Viewer's.
    let sense = if on.moves {
        egui::Sense::drag()
    } else {
        egui::Sense::hover()
    };
    let response = ui.interact(on.area, id, sense);
    let centre = vec2(
        (on.edges[0] + on.edges[2]) / 2.0,
        (on.edges[1] + on.edges[3]) / 2.0,
    );
    // The centre a pointer at `pos` gives a drag from `drag`.
    let moved_to = |drag: &Drag, pos: Pos2| {
        let moved = (pos - drag.origin) / on.photo.size();
        on.map.back(moved).map(|by| {
            let at = drag.centre + by;
            [at.x, at.y]
        })
    };
    let drag_id = id.with("drag");
    let mut drag: Option<Drag> = ctx.data(|d| d.get_temp(drag_id));
    let mut asked = Vec::new();
    let (origin, pos, down) = ui.input(|i| {
        (
            i.pointer.press_origin(),
            i.pointer.latest_pos(),
            i.pointer.primary_down(),
        )
    });
    let over = |at: Pos2| on.area.contains(at) && inside(&screen, at);
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = origin.filter(|at| on.moves && over(*at))
    {
        drag = Some(Drag {
            origin,
            centre,
            last: None,
            cancelled: false,
        });
        response.request_focus();
    }
    if let (Some(held), Some(pos)) = (&mut drag, pos)
        && !held.cancelled
        && down
        && response.dragged()
        && let Some(to) = moved_to(held, pos)
        && held.last != Some(to)
    {
        held.last = Some(to);
        asked.push(Asked::Move {
            centre: to,
            done: false,
        });
    }
    if let Some(held) = &mut drag
        && !held.cancelled
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        held.cancelled = true;
        if held.last.is_some() {
            asked.push(Asked::Cancel);
        }
    }
    if !down
        && let Some(ended) = drag.take()
        && let (Some(last), false) = (ended.last, ended.cancelled)
    {
        asked.push(Asked::Move {
            centre: last,
            done: true,
        });
    }
    ctx.data_mut(|d| match drag {
        Some(drag) => {
            d.insert_temp(drag_id, drag);
        }
        None => d.remove::<Drag>(drag_id),
    });
    // Esc kept only while a drag is under way, so the next one leaves the focus and the
    // cursor as another focused control's does.
    keep_keys(
        &ctx,
        id,
        egui::EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: drag.is_some(),
            ..Default::default()
        },
    );
    // The keys, while it has the focus and moves: a screen pixel, Shift ten.
    if response.has_focus() && on.moves && drag.is_none() {
        let pixel = 1.0 / ui.pixels_per_point();
        let steps = ui.input_mut(|i| {
            let mut steps = Vec::new();
            for (key, way) in [
                (Key::ArrowLeft, vec2(-1.0, 0.0)),
                (Key::ArrowRight, vec2(1.0, 0.0)),
                (Key::ArrowUp, vec2(0.0, -1.0)),
                (Key::ArrowDown, vec2(0.0, 1.0)),
            ] {
                // Shift's first: a plain arrow's match ignores Shift.
                if i.consume_key(Modifiers::SHIFT, key) {
                    steps.push(way * pixel * 10.0);
                }
                if i.consume_key(Modifiers::NONE, key) {
                    steps.push(way * pixel);
                }
            }
            steps
        });
        let mut at = centre;
        for step in steps {
            if let Some(by) = on.map.back(step / on.photo.size()) {
                at += by;
                asked.push(Asked::Move {
                    centre: [at.x, at.y],
                    done: true,
                });
            }
        }
    }
    if on.moves && (drag.is_some() || pos.is_some_and(|at| response.hovered() && over(at))) {
        ctx.set_cursor_icon(CursorIcon::Move);
    }

    let painter = ui.painter_at(on.area);
    let overlay = Overlay::new(&painter, on.photo, 1.0);
    let weight = if drag.is_some() {
        Weight::Selected
    } else {
        Weight::Normal
    };
    overlay.crop_area(corners, on.area, weight);
    // Round the area, which the geometries after the tool only turn and mirror.
    if response.has_focus() {
        overlay.focus_rect(Rect::from_points(&corners), weight);
    }

    // To screen readers.
    let words = translator(&ctx);
    let mut args = Args::new();
    args.set("tool", on.tool);
    let percent = |share: f32| words.format_number(f64::from(share) * 100.0, 0, false);
    for (name, edge) in ["left", "top", "right", "bottom"].iter().zip(on.edges) {
        args.set(*name, percent(edge));
    }
    let label = words.text_with("crop-area-photo", Some(&args));
    let value = words.text_with("crop-area-photo-at", Some(&args));
    response.widget_info(|| WidgetInfo::labeled(Role::Group, on.moves, &label));
    ctx.accesskit_node_builder(id, |node| node.set_value(value));
    asked
}

/// Whether `at` lies inside the convex quadrilateral through `corners`, on its edge too.
fn inside(corners: &[Pos2; 4], at: Pos2) -> bool {
    let sides = (0..4).map(|n| {
        let (a, b) = (corners[n], corners[(n + 1) % 4]);
        (b - a).x * (at - a).y - (b - a).y * (at - a).x
    });
    let sides: Vec<f32> = sides.collect();
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

#[cfg(test)]
mod tests;
