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

//! The marker on a slider's track, the handle that points at its value (decision 75,
//! `docs/gui.md`, How the rows are laid out): the shape the user chooses in Settings, the
//! same on the slider rows and the curve's handles.
//!
//! Everything that differs between shapes is answered here, so a component asks the
//! marker and never which shape it is: how it is drawn at rest, under the pointer and
//! while dragged ([`Marker::paint`]), and where its travel stops short of a track's ends
//! so it stays whole ([`Marker::travel`]). Each shape's size is the theme's
//! (`sizes.marker_*`), larger in Touch mode, and both follow it ([`Marker::size`]). Each
//! takes the pointer where its component's strip does, so none has a hit area of its own.
//! The app sets the shape once, as it sets the theme ([`set_marker`]); a new shape is a
//! variant here and its size tokens, and nothing else.

use apertrust_base::settings::Choice;
use egui::{
    Color32, Id, Painter, Pos2, Rangef, Rect, Response, Shape, Stroke, StrokeKind, Vec2, pos2, vec2,
};

use crate::Theme;
use crate::theme::Sizes;

/// The marker's shapes, each centred on the track's middle, at the theme's sizes: in
/// Standard as below, in Touch mode 18 points high.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Marker {
    /// darktable's, 13 × 11 points, pointing at the value from below.
    Triangle,
    /// 11 points across.
    Circle,
    /// 10 × 11 points, its corners rounded 2.5: the default.
    #[default]
    Square,
}

/// The slider marker setting's options (decision 43).
impl Choice for Marker {
    const OPTIONS: &'static [(Marker, &'static str)] = &[
        (Marker::Triangle, "triangle"),
        (Marker::Circle, "circle"),
        (Marker::Square, "square"),
    ];
}

/// The width of a handle's outline, and of its border while dragged, in every size.
const OUTLINE: f32 = 1.5;
/// The centre line the circle and the square show while dragged: 3.5 points of an
/// 11-point marker as the wireframe draws it, grown with the marker's height.
const CENTRE_LINE: f32 = 3.5;
const CENTRE_LINE_OF: f32 = 11.0;
const CENTRE_LINE_WIDTH: f32 = 1.0;
/// The triangle's stop: 5 points of a 13-point base, as the wireframe has it, the base's
/// corners past it trimmed at the track's ends; grown with its width.
const TRIANGLE_STOP: f32 = 5.0;
const TRIANGLE_STOP_OF: f32 = 13.0;

impl Marker {
    pub const ALL: [Marker; 3] = [Marker::Triangle, Marker::Circle, Marker::Square];

    /// Its width and height in `sizes`, before its outline, which adds half the outline's
    /// width all round.
    pub fn size(self, sizes: &Sizes) -> Vec2 {
        match self {
            Marker::Triangle => vec2(sizes.marker_triangle_width, sizes.marker_triangle_height),
            Marker::Circle => Vec2::splat(sizes.marker_circle),
            Marker::Square => vec2(sizes.marker_square_width, sizes.marker_square_height),
        }
    }

    /// How far its travel stops short of each end of a track in `sizes`: half its width
    /// where it crosses the track plus half its outline, so it sits flush with the end; in
    /// Standard 5 points for the triangle, 6.25 for the circle and 5.75 for the square.
    pub fn stop(self, sizes: &Sizes) -> f32 {
        match self {
            Marker::Triangle => sizes.marker_triangle_width * TRIANGLE_STOP / TRIANGLE_STOP_OF,
            Marker::Circle | Marker::Square => (self.size(sizes).x + OUTLINE) / 2.0,
        }
    }

    /// Where its centre runs along `track`, a track's span in x, in `sizes`: short of each
    /// end by its stop, or the track's middle alone on a track too short for that.
    pub fn travel(self, track: Rangef, sizes: &Sizes) -> Rangef {
        let stop = self.stop(sizes).min(track.span() / 2.0);
        Rangef::new(track.min + stop, track.max - stop)
    }

    /// Paints it centred on `centre` for `response`, the control that moves it: brighter
    /// under the pointer, and while dragged with an accent border just inside its edge, so
    /// it never grows, the circle and the square adding a short centre line in the accent.
    /// `fade` dims it on a disabled row. A marker that can't move looks as it always does.
    pub(crate) fn paint(
        self,
        painter: &Painter,
        centre: Pos2,
        response: &Response,
        t: &Theme,
        fade: impl Fn(Color32) -> Color32,
    ) {
        let movable = response.sense.senses_drag();
        let dragged = movable && response.is_pointer_button_down_on();
        let hovered = movable && (dragged || response.hovered());
        let fill = fade(if hovered {
            t.colors.slider_handle_hover
        } else {
            t.colors.slider_handle
        });
        let outline = Stroke::new(OUTLINE, t.colors.slider_handle_outline);
        // The outline's inner half covers the fill's edge; the border starts where it ends.
        let border = Stroke::new(OUTLINE, fade(t.colors.slider_handle_active));
        let size = self.size(&t.sizes);
        let half = size / 2.0;
        match self {
            Marker::Triangle => {
                let points = [
                    pos2(centre.x, centre.y - half.y),
                    pos2(centre.x + half.x, centre.y + half.y),
                    pos2(centre.x - half.x, centre.y + half.y),
                ];
                painter.add(Shape::convex_polygon(points.to_vec(), fill, outline));
                if dragged {
                    painter.add(Shape::closed_line(inset(points, OUTLINE).to_vec(), border));
                }
            }
            Marker::Circle => {
                painter.circle(centre, half.x, fill, outline);
                if dragged {
                    painter.circle_stroke(centre, half.x - OUTLINE, border);
                }
            }
            Marker::Square => {
                let rect = Rect::from_center_size(centre, size);
                let radius = t.sizes.marker_square_radius;
                painter.rect(rect, radius, fill, outline, StrokeKind::Middle);
                if dragged {
                    // The border's corners half the square's, as the wireframe rounds them.
                    let inner = rect.shrink(OUTLINE);
                    painter.rect_stroke(inner, radius / 2.0, border, StrokeKind::Middle);
                }
            }
        }
        if dragged && self != Marker::Triangle {
            let half = size.y * CENTRE_LINE / CENTRE_LINE_OF / 2.0;
            painter.line_segment(
                [
                    pos2(centre.x, centre.y - half),
                    pos2(centre.x, centre.y + half),
                ],
                Stroke::new(CENTRE_LINE_WIDTH, border.color),
            );
        }
    }
}

/// Makes `marker` the one every slider and curve draws, from the next frame.
pub fn set_marker(ctx: &egui::Context, marker: Marker) {
    ctx.data_mut(|data| data.insert_temp(marker_id(), marker));
}

/// The marker in use; the default until [`set_marker`] is called.
pub fn marker(ctx: &egui::Context) -> Marker {
    ctx.data(|data| data.get_temp::<Marker>(marker_id()))
        .unwrap_or_default()
}

fn marker_id() -> Id {
    Id::unique("apertrust-ui marker")
}

/// The triangle `points` with every edge moved `by` inwards: scaled about its incentre.
fn inset(points: [Pos2; 3], by: f32) -> [Pos2; 3] {
    let [a, b, c] = points;
    let sides = [(b - c).length(), (c - a).length(), (a - b).length()];
    let perimeter: f32 = sides.iter().sum();
    let centre =
        (a.to_vec2() * sides[0] + b.to_vec2() * sides[1] + c.to_vec2() * sides[2]) / perimeter;
    let area = (b - a).x * (c - a).y - (b - a).y * (c - a).x;
    let radius = area.abs() / perimeter;
    let scale = ((radius - by) / radius).max(0.0);
    points.map(|p| (centre + (p.to_vec2() - centre) * scale).to_pos2())
}

#[cfg(test)]
mod tests {
    use egui::{Id, LayerId, Order, Painter, Pos2, Rangef, Rect, Sense, pos2, vec2};

    use super::{Marker, inset};
    use crate::{Mode, Theme};

    #[test]
    fn an_inset_handle_keeps_its_edges_parallel_at_the_distance() {
        let triangle = [pos2(0.0, -6.5), pos2(6.5, 4.5), pos2(-6.5, 4.5)];
        let inner = inset(triangle, 1.5);
        // Each inner corner lies 1.5 from both edges it sits between.
        let distance = |p: egui::Pos2, from: egui::Pos2, to: egui::Pos2| {
            let edge = to - from;
            ((p - from).x * edge.y - (p - from).y * edge.x).abs() / edge.length()
        };
        for i in 0..3 {
            let (prev, next) = (triangle[(i + 2) % 3], triangle[(i + 1) % 3]);
            assert!((distance(inner[i], triangle[i], prev) - 1.5).abs() < 1e-4);
            assert!((distance(inner[i], triangle[i], next) - 1.5).abs() < 1e-4);
        }
    }

    #[test]
    fn each_marker_stops_flush_with_the_track_s_ends() {
        let track = Rangef::new(10.0, 210.0);
        for (mode, stops) in [
            (Mode::Standard, [5.0, 6.25, 5.75]),
            // The triangle's 5 of 13 at 21 wide; the others half of 18 and 16, and the
            // outline's half.
            (Mode::Touch, [21.0 * 5.0 / 13.0, 9.75, 8.75]),
        ] {
            let sizes = &Theme::default().in_mode(mode).sizes;
            for (marker, stop) in Marker::ALL.into_iter().zip(stops) {
                assert_eq!(
                    marker.travel(track, sizes),
                    Rangef::new(10.0 + stop, 210.0 - stop),
                    "{mode:?} {marker:?}"
                );
            }
            // On a track too short for its stops, the middle.
            assert_eq!(
                Marker::Circle.travel(Rangef::new(0.0, 8.0), sizes),
                Rangef::point(4.0)
            );
        }
    }

    /// Each shape as drawn, its outline included, which adds 1.5 to its width and its
    /// height: Standard's sizes, and in Touch mode 18 points high in the same proportions.
    #[test]
    fn each_marker_is_drawn_at_its_mode_s_size() {
        for (mode, sizes) in [
            (Mode::Standard, [(13.0, 11.0), (11.0, 11.0), (10.0, 11.0)]),
            (Mode::Touch, [(21.0, 18.0), (18.0, 18.0), (16.0, 18.0)]),
        ] {
            let t = Theme::default().in_mode(mode);
            for (marker, (width, height)) in Marker::ALL.into_iter().zip(sizes) {
                let drawn = drawn(marker, &t);
                assert_eq!(
                    drawn.size(),
                    vec2(width + 1.5, height + 1.5),
                    "{mode:?} {marker:?}"
                );
                assert_eq!(drawn.center(), CENTRE, "{mode:?} {marker:?}");
            }
        }
    }

    const CENTRE: Pos2 = pos2(50.0, 50.0);

    /// What painting `marker` at rest at [`CENTRE`] covers, in `t`.
    fn drawn(marker: Marker, t: &Theme) -> Rect {
        let ctx = egui::Context::default();
        let layer = LayerId::new(Order::Foreground, Id::unique("marker"));
        let mut covered = Rect::NOTHING;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let response = ui.allocate_response(vec2(10.0, 10.0), Sense::hover());
            let painter = Painter::new(ui.ctx().clone(), layer, Rect::EVERYTHING);
            marker.paint(&painter, CENTRE, &response, t, |c| c);
            covered = ui.ctx().graphics(|layers| {
                layers.get(layer).map_or(Rect::NOTHING, |shapes| {
                    shapes
                        .all_entries()
                        .map(|clipped| clipped.shape.visual_bounding_rect())
                        .fold(Rect::NOTHING, |all, rect| all.union(rect))
                })
            });
        });
        output.textures_delta.clear();
        covered
    }
}
