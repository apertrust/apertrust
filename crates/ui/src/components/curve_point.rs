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

//! A point on a graph widget (`docs/gui.md`, How the rows are laid out): the one look
//! every graph draws its points with, as the slider's marker is the one look of a track's
//! handle.
//!
//! Everything about a point's look is answered here, so a widget tells it the point's
//! state and never decides the look itself ([`CurvePoint::paint`]): a dot in the slider
//! handle's colour with its outline at rest, a point larger under the pointer and while
//! dragged, in the accent while lit, and the focus ring round a chosen point while the
//! widget has the focus and focus rings show. The tone curve lights its chosen point; an
//! equalizer lights a node only while a drag moves it. Its size is the theme's
//! (`sizes.curve_point`), larger in Touch mode ([`CurvePoint::size`]). It holds no hit
//! area: each widget keeps its own.

use egui::{Color32, Painter, Pos2, Stroke};

use super::focus_ring_round;
use crate::Theme;
use crate::theme::Sizes;

/// A point's state, which decides how it is drawn: at rest when none is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CurvePoint {
    /// Under the pointer, or within the reach the widget gives it.
    pub hovered: bool,
    /// The point a drag is moving.
    pub dragged: bool,
    /// The widget's selected point, while it has the focus or is dragged: the focus ring
    /// round it while the widget has the focus.
    pub chosen: bool,
    /// Drawn in the accent: the tone curve's chosen point, an equalizer's node only while
    /// a drag moves it.
    pub lit: bool,
    /// The widget has the focus, so a chosen point shows the focus ring.
    pub focused: bool,
}

/// The width of a point's outline, as the marker's.
const OUTLINE: f32 = 1.5;
/// How much the radius grows under the pointer and while dragged.
const GROW: f32 = 1.0;
/// The ground between the outline and the focus ring, which puts the ring's middle 3
/// points out from the point's edge.
const FOCUS_GAP: f32 = 1.5;

impl CurvePoint {
    /// Its diameter in `sizes` at rest, before its outline, which adds half the outline's
    /// width all round: 9 points in Standard, 14 in Touch mode.
    pub fn size(sizes: &Sizes) -> f32 {
        sizes.curve_point
    }

    /// Paints it centred on `centre`: its fill the slider handle's, the accent while lit,
    /// with the handle's outline, its radius a point larger while hovered or dragged, and
    /// the focus ring round it while chosen with the widget focused. `fade` dims the whole
    /// point, its fill and its outline, on a disabled widget.
    pub(crate) fn paint(
        self,
        painter: &Painter,
        centre: Pos2,
        t: &Theme,
        fade: impl Fn(Color32) -> Color32,
    ) {
        let radius = if self.hovered || self.dragged {
            Self::size(&t.sizes) / 2.0 + GROW
        } else {
            Self::size(&t.sizes) / 2.0
        };
        let fill = if self.lit {
            t.colors.accent
        } else {
            t.colors.slider_handle
        };
        painter.circle(
            centre,
            radius,
            fade(fill),
            Stroke::new(OUTLINE, fade(t.colors.slider_handle_outline)),
        );
        if self.chosen && self.focused {
            focus_ring_round(painter, centre, radius + OUTLINE / 2.0 + FOCUS_GAP, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::epaint::CircleShape;
    use egui::{Color32, Id, LayerId, Order, Painter, Rect, Shape, pos2};

    use super::CurvePoint;
    use crate::{Mode, Theme};

    /// The circles painting `point` at the origin paints, in `t`, each with its radius,
    /// fill and stroke; `fade` as a widget passes it.
    fn painted(
        point: CurvePoint,
        t: &Theme,
        fade: impl Fn(Color32) -> Color32,
    ) -> Vec<CircleShape> {
        let ctx = egui::Context::default();
        let layer = LayerId::new(Order::Foreground, Id::unique("curve point"));
        let mut circles = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = Painter::new(ui.ctx().clone(), layer, Rect::EVERYTHING);
            point.paint(&painter, pos2(0.0, 0.0), t, &fade);
            circles = ui.ctx().graphics(|layers| {
                layers.get(layer).map_or(Vec::new(), |shapes| {
                    shapes
                        .all_entries()
                        .filter_map(|clipped| match &clipped.shape {
                            Shape::Circle(circle) => Some(*circle),
                            _ => None,
                        })
                        .collect()
                })
            });
        });
        output.textures_delta.clear();
        circles
    }

    /// At rest, a dot 9 points across in the slider handle's colour with its 1.5-point
    /// outline, and nothing else.
    #[test]
    fn at_rest_it_is_the_slider_handle_s_dot() {
        let t = Theme::default();
        let circles = painted(CurvePoint::default(), &t, |c| c);
        assert_eq!(circles.len(), 1);
        let dot = circles[0];
        assert_eq!(dot.radius, 4.5);
        assert_eq!(dot.fill, t.colors.slider_handle);
        assert_eq!(dot.stroke.width, 1.5);
        assert_eq!(dot.stroke.color, t.colors.slider_handle_outline);
    }

    /// Hovered or dragged, its radius a point larger, the same colours.
    #[test]
    fn hovered_or_dragged_it_grows_a_point() {
        let t = Theme::default();
        for point in [
            CurvePoint {
                hovered: true,
                ..CurvePoint::default()
            },
            CurvePoint {
                dragged: true,
                ..CurvePoint::default()
            },
        ] {
            let circles = painted(point, &t, |c| c);
            assert_eq!(circles.len(), 1, "{point:?}");
            assert_eq!(circles[0].radius, 5.5, "{point:?}");
            assert_eq!(circles[0].fill, t.colors.slider_handle, "{point:?}");
        }
    }

    /// Lit, it is the accent, and no ring.
    #[test]
    fn lit_it_is_the_accent() {
        let t = Theme::default();
        let lit = CurvePoint {
            lit: true,
            ..CurvePoint::default()
        };
        let circles = painted(lit, &t, |c| c);
        assert_eq!(circles.len(), 1);
        assert_eq!(circles[0].fill, t.colors.accent);
    }

    /// Chosen with the widget focused, the focus ring round it, its middle 3 points out from
    /// the point's edge, its fill the accent only where it is lit too, as an equalizer's
    /// chosen node at rest is not.
    #[test]
    fn chosen_it_takes_the_focus_ring_while_focused() {
        let t = Theme::default();
        let chosen = CurvePoint {
            chosen: true,
            focused: true,
            ..CurvePoint::default()
        };
        let circles = painted(chosen, &t, |c| c);
        assert_eq!(circles.len(), 2);
        assert_eq!(circles[0].fill, t.colors.slider_handle);
        let ring = circles[1];
        assert_eq!(ring.radius, 4.5 + 3.0);
        assert_eq!(ring.fill, Color32::TRANSPARENT);
        assert_eq!(ring.stroke.color, t.colors.focus_ring);
        assert_eq!(ring.stroke.width, t.shape.focus_width);

        let circles = painted(
            CurvePoint {
                lit: true,
                ..chosen
            },
            &t,
            |c| c,
        );
        assert_eq!(circles.len(), 2);
        assert_eq!(circles[0].fill, t.colors.accent);

        // Chosen, the widget not focused, no ring.
        let circles = painted(
            CurvePoint {
                focused: false,
                ..chosen
            },
            &t,
            |c| c,
        );
        assert_eq!(circles.len(), 1);

        // A point not chosen shows no ring, whatever the focus.
        let circles = painted(
            CurvePoint {
                focused: true,
                ..CurvePoint::default()
            },
            &t,
            |c| c,
        );
        assert_eq!(circles.len(), 1);
    }

    /// On a disabled widget the whole point, its fill and its outline, is dimmed through the
    /// widget's `fade`.
    #[test]
    fn disabled_its_fill_and_outline_are_dimmed_by_the_widget() {
        let t = Theme::default();
        let dim = |c: Color32| c.gamma_multiply(0.6);
        let circles = painted(CurvePoint::default(), &t, dim);
        assert_eq!(circles[0].fill, dim(t.colors.slider_handle));
        assert_eq!(circles[0].stroke.color, dim(t.colors.slider_handle_outline));
    }

    /// Its size is the theme's, 9 points in Standard and 14 in Touch mode, and it is drawn
    /// at it.
    #[test]
    fn its_size_follows_the_theme_and_is_larger_in_touch_mode() {
        for (mode, size) in [(Mode::Standard, 9.0), (Mode::Touch, 14.0)] {
            let t = Theme::default().in_mode(mode);
            assert_eq!(CurvePoint::size(&t.sizes), size, "{mode:?}");
            let circles = painted(CurvePoint::default(), &t, |c| c);
            assert_eq!(circles[0].radius, size / 2.0, "{mode:?}");
        }
    }
}
