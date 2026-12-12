// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2018-2026  darktable developers (ported from src/iop/toneequal.c)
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

//! A reading photo mode's marks (decision 139), the Tone equalizer's Adjust on the photo
//! first: darktable's exposure cursor at the pointer (`toneequal.c`, `gui_post_expose`,
//! `draw_exposure_cursor`, `match_color_to_background` and `cairo_draw_hatches` at the
//! reference release), a fixed tone's pin and a fixed range. The cursor's sizes are
//! darktable's, in points at every zoom; its greys are the photo's own tones, darktable's
//! `(2^EV)^(1/2.2)`, which the overlay alone draws in place of its white and black.

use std::f32::consts::{FRAC_PI_4, PI};

use egui::emath::GuiRounding as _;
use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::{Labelled, Mark, Overlay, Weight};

/// The outer disc's radius, the tone as it is (`outer_radius`).
const OUTER: f32 = 16.0;
/// The inner disc's radius, the tone after the change.
const INNER: f32 = OUTER / 2.0;
/// darktable's `inner_padding`.
const PADDING: f32 = 4.0;
/// How far from the centre the change's arc runs (`setting_offset_x`).
const ARC: f32 = OUTER + 4.0 * PADDING;
/// The arc's width, twice darktable's `fill_width`.
const ARC_WIDTH: f32 = 8.0;
/// The level line's and the crosshair's width.
const THIN: f32 = 1.5;
/// The discs' opacity, and the label's plate's.
const DISC: f32 = 0.9;
const PLATE: f32 = 0.75;
/// The hatches' grey, as darktable sets it, its width a point, and how many cross each
/// disc.
const HATCH: f32 = 0.3;
const HATCHES_OUTER: i32 = 6;
const HATCHES_INNER: i32 = 3;

/// The tones a reading photo mode's mark shows, in EV: the zone at its place as it is,
/// and after the tool's change there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tones {
    pub before: f32,
    pub after: f32,
}

impl Overlay<'_> {
    /// darktable's exposure cursor at `at`, in the photo's coordinates, the pointer's
    /// place: the change as an arc on the left, from the level line up 45° an EV for a
    /// raise and down for a lowering, the level line and the crosshair, all in the shade
    /// darktable matches to the tone after; an outer disc in the grey of the tone as it is
    /// and an inner one in the grey after the change, each hatched above 0 EV; and
    /// `label`, the zone, on a plate in the grey after, in that shade. With no `tones`,
    /// nothing read, its discs are empty rings and its lines and `label`, a dash, where
    /// darktable writes its text, the overlay's white over its black, which every photo
    /// shows.
    pub fn tone(&self, at: Pos2, tones: Option<Tones>, label: &str) {
        let centre = self.snap(self.to_screen(at), THIN);
        let Some(tones) = tones else {
            let mut mark = Mark::new(Weight::Normal)
                .circle(at, OUTER)
                .circle(at, INNER);
            for [from, to] in level_and_crosshair(centre) {
                mark = mark.line([from, to].map(|p| self.on_photo(p)));
            }
            self.stroke(&mark);
            self.label(at, vec2(ARC, 0.0), Align2::LEFT_CENTER, label);
            return;
        };
        let ink = shade(background(tones.after), 1.0);
        let change = tones.after - tones.before;
        let arc = arc(centre, ARC, PI, PI + change * FRAC_PI_4);
        if arc.len() > 1 {
            (self.painter).add(Shape::line(arc, Stroke::new(ARC_WIDTH, ink)));
        }
        for line in level_and_crosshair(centre) {
            (self.painter).line_segment(line, Stroke::new(THIN, ink));
        }
        self.discs(centre, tones);
        self.plate(centre, tones.after, label);
    }

    /// A fixed tone at `at`, in the photo's coordinates: the cursor's two discs in its
    /// greys, ringed in the overlay's line, and `label`, the zone, on the cursor's plate
    /// ([`Overlay::tone`]). With no `tones` its ring alone and `label`, a dash, as the
    /// overlay labels a mark.
    pub fn pin(&self, at: Pos2, tones: Option<Tones>, label: &str) {
        let centre = self.snap(self.to_screen(at), THIN);
        if let Some(tones) = tones {
            self.discs(centre, tones);
        }
        self.stroke(&Mark::new(Weight::Normal).circle(at, OUTER));
        match tones {
            Some(tones) => self.plate(centre, tones.after, label),
            None => {
                self.label(at, vec2(ARC, 0.0), Align2::LEFT_CENTER, label);
            }
        }
    }

    /// A fixed range over `area`, in the photo's coordinates: the pickers' area mark at the
    /// secondary weight, its line dashed, and `label`, its darkest to brightest zones, where
    /// the pickers put an area's ([`Overlay::mark_label`]), inside `shown`.
    pub fn range(&self, area: Rect, label: &str, shown: Rect) {
        self.stroke(&Mark::new(Weight::Secondary).rect(area));
        self.mark_label(
            Labelled::Area {
                area,
                focused: false,
            },
            label,
            shown,
        );
    }

    /// The cursor's discs at `centre`, on screen: the outer in the grey of the tone before,
    /// the inner in the grey after, each hatched above 0 EV (`draw_exposure_cursor`).
    fn discs(&self, centre: Pos2, tones: Tones) {
        for (radius, ev, hatches) in [
            (OUTER, tones.before, HATCHES_OUTER),
            (INNER, tones.after, HATCHES_INNER),
        ] {
            (self.painter).circle_filled(centre, radius, shade(ev, DISC));
            if ev > 0.0 {
                let stroke = Stroke::new(1.0, grey(HATCH, 1.0));
                for line in hatches_in(centre, radius, hatches) {
                    self.painter.line_segment(line, stroke);
                }
            }
        }
    }

    /// `label` on a plate in the grey of the tone `after`, right of the cursor's outer disc
    /// at `centre`, on screen, in the shade darktable matches to it.
    fn plate(&self, centre: Pos2, after: f32, label: &str) {
        let font = FontId::proportional(self.t.text.small);
        let ink = shade(background(after), 1.0);
        let galley = (self.painter).layout_no_wrap(label.to_owned(), font, ink);
        let size = galley.size() + vec2(4.0, 2.0) * PADDING;
        let min = pos2(centre.x + OUTER + 2.0 * PADDING, centre.y - size.y / 2.0);
        let plate = Rect::from_min_size(min, size);
        (self.painter).rect_filled(plate, 0.0, shade(after, PLATE));
        let ppp = self.painter.pixels_per_point();
        let text = (plate.min + vec2(2.0, 1.0) * PADDING).round_to_pixels(ppp);
        self.painter.galley(text, galley, ink);
    }

    /// Where `at`, on screen, is in the photo's coordinates.
    fn on_photo(&self, at: Pos2) -> Pos2 {
        let r = self.photo;
        let share = |v: f32, min: f32, side: f32| if side > 0.0 { (v - min) / side } else { 0.0 };
        pos2(
            share(at.x, r.min.x, r.width()),
            share(at.y, r.min.y, r.height()),
        )
    }
}

/// The grey of `ev`, darktable's `get_shade_from_luminance` of `2^ev`: its display gamma
/// of 2.2, at `alpha`.
fn shade(ev: f32, alpha: f32) -> Color32 {
    grey(ev.exp2().powf(1.0 / 2.2), alpha)
}

/// The grey `value`, 0 to 1 as cairo takes it, clamped, at `alpha`.
fn grey(value: f32, alpha: f32) -> Color32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(byte(value), byte(value), byte(value), byte(alpha))
}

/// The EV whose grey reads against the tone `ev`, darktable's `match_color_to_background`:
/// 2.5 EV under a tone above −2.5 EV, capped at 0 EV first, and 2.5 EV over a darker one,
/// floored at −5 EV first.
fn background(ev: f32) -> f32 {
    if ev > -2.5 {
        ev.min(0.0) - 2.5
    } else {
        ev.max(-5.0) + 2.5
    }
}

/// The level line, either side of the outer disc, and the crosshair, above and below it,
/// at `centre` on screen, as darktable strokes them.
fn level_and_crosshair(centre: Pos2) -> [[Pos2; 2]; 4] {
    let at = |x: f32, y: f32| centre + vec2(x, y);
    let reach = ARC + ARC_WIDTH / 2.0;
    [
        [at(OUTER + 2.0 * PADDING, 0.0), at(OUTER, 0.0)],
        [at(-OUTER, 0.0), at(-ARC - 4.0 * PADDING, 0.0)],
        [at(0.0, reach), at(0.0, OUTER)],
        [at(0.0, -OUTER), at(0.0, -reach)],
    ]
}

/// Points along the arc of `radius` round `centre`, on screen, from angle `from` to `to`,
/// as cairo measures them, clockwise from the right on a screen whose y grows down: a
/// point every 3° or so.
fn arc(centre: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = ((to - from).abs() / 3f32.to_radians()).ceil() as usize;
    if steps == 0 {
        return Vec::new();
    }
    (0..=steps)
        .map(|i| {
            let angle = from + (to - from) * i as f32 / steps as f32;
            centre + radius * vec2(angle.cos(), angle.sin())
        })
        .collect()
}

/// darktable's hatches over a disc of `radius` at `centre`, on screen: `count` lines
/// across its bounding square from top left to bottom right, shifted along by its width
/// over `count`, and one more each side, each cut to the disc, as darktable clips them.
fn hatches_in(centre: Pos2, radius: f32, count: i32) -> Vec<[Pos2; 2]> {
    let step = 2.0 * radius / count as f32;
    let along = vec2(2.0 * radius, 2.0 * radius);
    (-count / 2 - 1..=count / 2 + 1)
        .filter_map(|i| {
            let start = centre + vec2(-radius + i as f32 * step, -radius);
            // Where start + t·along meets the circle: a t² + b t + c = 0.
            let q = start - centre;
            let a = along.dot(along);
            let b = 2.0 * q.dot(along);
            let c = q.dot(q) - radius * radius;
            let root = (b * b - 4.0 * a * c).sqrt();
            if root.is_nan() || root == 0.0 {
                return None;
            }
            let t = [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)].map(|t| t.clamp(0.0, 1.0));
            (t[1] > t[0]).then(|| t.map(|t| start + t * along))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// darktable's ink against a tone: light over the darker mid-tones, dark over the
    /// lighter ones, mid-grey at both ends; and the greys its cairo calls set.
    #[test]
    fn the_greys_are_darktable_s() {
        for (tone, ink) in [
            (-12.0, -2.5),
            (-5.0, -2.5),
            (-3.0, -0.5),
            (-2.5, 0.0),
            (-2.4, -4.9),
            (-1.0, -3.5),
            (0.0, -2.5),
            (2.0, -2.5),
        ] {
            assert!(
                (background(tone) - ink).abs() < 1e-6,
                "{tone}: {}",
                background(tone)
            );
        }
        assert_eq!(shade(0.0, 1.0), Color32::WHITE);
        assert_eq!(
            shade(-1.0, DISC),
            Color32::from_rgba_unmultiplied(186, 186, 186, 230)
        );
        assert_eq!(shade(3.0, 1.0), Color32::WHITE);
        assert_eq!(grey(HATCH, 1.0), Color32::from_gray(77));
    }

    /// The hatches lie inside their disc, parallel to its diagonal, darktable's count and
    /// one more each side, every one crossing it.
    #[test]
    fn the_hatches_cross_the_disc() {
        let centre = pos2(40.0, 30.0);
        for (radius, count, lines) in [(OUTER, HATCHES_OUTER, 9), (INNER, HATCHES_INNER, 5)] {
            let hatches = hatches_in(centre, radius, count);
            assert_eq!(hatches.len(), lines, "{radius}");
            for [from, to] in hatches {
                for end in [from, to] {
                    assert!((end - centre).length() <= radius + 1e-3, "{end:?}");
                }
                let along = to - from;
                assert!(
                    (along.x - along.y).abs() < 1e-3 && along.x > 0.0,
                    "{along:?}"
                );
            }
        }
    }

    /// The change's arc starts at the level line on the left and turns 45° an EV, up for
    /// a raise and down for a lowering; no change draws none.
    #[test]
    fn the_arc_turns_45_degrees_an_ev() {
        let centre = pos2(100.0, 100.0);
        for change in [-2.0f32, -0.5, 0.25, 1.2, 2.0] {
            let points = arc(centre, ARC, PI, PI + change * FRAC_PI_4);
            let (first, last) = (points[0], *points.last().unwrap());
            assert!((first - pos2(centre.x - ARC, centre.y)).length() < 1e-3);
            for point in &points {
                assert!(((*point - centre).length() - ARC).abs() < 1e-3);
            }
            let turned = (centre.y - last.y).atan2(centre.x - last.x);
            assert!(
                (turned - change * FRAC_PI_4).abs() < 1e-4,
                "{change}: {turned}"
            );
        }
        assert!(arc(centre, ARC, PI, PI).is_empty());
    }
}
