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

//! The colour wheels: four wheels two by two, each a tonal range's hue, chroma and
//! luminance, as the wireframe's Colour balance board draws them (decision 138), its sizes
//! scaled to the width the row has.
//!
//! - **A wheel:** its name over it, underlined in the accent while it is selected; its hue
//!   ring, a smooth gradient through the colours the caller gives, as thick as a slider's
//!   track; inside it the point, its angle the hue and its distance from the centre the
//!   chroma, ⊙ at no chroma and an open circle once moved, a small dot always marking the
//!   centre under it; the arc at its left its chroma alone, from none at its foot to the
//!   most at its top, and the arc at its right its luminance, darkest at its foot, 0 at its
//!   middle, each in the colours the caller gives and with a radial tick at its value.
//! - **Pointer:** a press on a wheel selects it. A drag of the point, from anywhere inside
//!   the ring, moves it with the pointer, setting hue and chroma; a drag of an arc moves its
//!   value with the pointer's height, the arc's own height its whole span. A press moves
//!   nothing, so a click only selects. A drag reports each change and once more, done, on
//!   release, so history merges it into one step. A double-click on a wheel resets its hue,
//!   chroma and luminance, as a slider's resets its value.
//! - **Keys:** each wheel is a focus stop, as a radio button is, and Space or Enter selects
//!   it; the rows under the wheels, which show the selected wheel's values, take the keys
//!   for them.
//! - **Screen readers:** the wheels are a radio group named by its full name and described
//!   by its keys, each wheel a radio button named by its name, the selected one checked.
//!
//! It knows no tool: the caller gives each wheel's values, already where they lie on the
//! wheel, and the colours.

use egui::{
    Color32, FontFamily, FontId, Painter, Pos2, Rect, Role, Sense, Stroke, Ui, UiBuilder, Vec2,
    WidgetInfo,
    epaint::{PathShape, PathStroke},
    pos2, vec2,
};

use super::focus_ring;
use crate::Tip as _;
use crate::{Theme, fonts, theme, touch, translator};

/// The board's frame, in its units, which the row's width scales: two wheels across.
const WIDTH: f32 = 296.0;
const HEIGHT: f32 = 264.0;
/// Each wheel's centre on the board: Global and Shadows, then Mid-tones and Highlights.
const CENTRES: [(f32, f32); 4] = [(74.0, 76.0), (222.0, 76.0), (74.0, 208.0), (222.0, 208.0)];
/// Where each name's baseline lies above its wheel's centre, and its underline below the
/// baseline.
const NAME: f32 = 60.0;
const UNDER_NAME: f32 = 6.0;
/// The hue ring's radius, and how far from the centre the point lies at the most chroma.
const RING: f32 = 38.0;
const REACH: f32 = RING - 8.0;
/// The arcs' radius, and the degrees each spans, counter-clockwise from the right: chroma's
/// from none at its foot to the most at its top, luminance's from its darkest to its
/// lightest.
const ARC: f32 = RING + 9.0;
const CHROMA_ARC: (f32, f32) = (235.0, 125.0);
const LUMINANCE_ARC: (f32, f32) = (-55.0, 55.0);
/// How far the hues are turned counter-clockwise from the right: where 0° lies.
const TURN: f32 = 15.0;
/// The arcs' width; the ring is a slider track thick (`shape.track`).
const LINE: f32 = 3.0;
/// How far apart, in pixels on the screen, the points of the ring and the arcs lie, so they
/// stay round at any size.
const SPACING: f32 = 2.0;
/// A tick's half length across its arc, its width and its dark edge's.
const TICK: f32 = 5.0;
const TICK_WIDTH: f32 = 2.0;
const TICK_EDGE: f32 = 4.5;
/// The point: a circle, its line, and the dot at its centre at no chroma; the dot always at
/// the wheel's centre, under the point.
const POINT: f32 = 4.5;
const POINT_LINE: f32 = 1.5;
const DOT: f32 = 1.5;
/// The underline under the selected wheel's name.
const UNDERLINE: f32 = 1.5;
/// How far either way of an arc a press takes it.
const ARC_HOLD: f32 = 7.0;
/// How dim disabled wheels are, as a disabled slider row.
const DISABLED: f32 = 0.6;

/// One wheel as the caller shows it, its values where they lie on the wheel.
#[derive(Clone, Copy, Debug)]
pub struct ColourWheel<'a> {
    /// Its translated name, over it and for screen readers.
    pub name: &'a str,
    /// Its hue, in degrees.
    pub hue: f32,
    /// Its chroma, from 0 at the centre and the left arc's foot to 1 at the ring and the
    /// arc's top.
    pub chroma: f32,
    /// Its luminance, from −1 at the right arc's foot through 0 at its middle to 1 at its
    /// top.
    pub luminance: f32,
    /// The left arc's colours along it, each at its place from 0 at its foot to 1 at its
    /// top, as a slider track's gradient; the arc is plain without them.
    pub chroma_arc: &'a [(f32, Color32)],
    /// The right arc's, likewise.
    pub luminance_arc: &'a [(f32, Color32)],
}

/// What the user did to the wheels this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColourWheelsAction {
    /// The wheel, counted from 0, selected.
    Select(usize),
    /// The wheel's point moved: its hue in degrees, from 0 up to 360, and its chroma, 0 to
    /// 1. `done` on release.
    Point {
        wheel: usize,
        hue: f32,
        chroma: f32,
        done: bool,
    },
    /// The wheel's left arc moved: its chroma, 0 to 1.
    Chroma {
        wheel: usize,
        chroma: f32,
        done: bool,
    },
    /// The wheel's right arc moved: its luminance, −1 to 1.
    Luminance {
        wheel: usize,
        luminance: f32,
        done: bool,
    },
    /// The wheel's hue, chroma and luminance back to their defaults, by a double-click.
    Reset(usize),
}

pub struct ColourWheels<'a> {
    name: &'a str,
    wheels: &'a [ColourWheel<'a>; 4],
    selected: usize,
    ring: &'a [Color32],
    enabled: bool,
}

/// What a drag holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Point,
    Chroma,
    Luminance,
}

/// A drag under way, kept in egui's memory between frames.
#[derive(Clone, Copy, Debug)]
struct Drag {
    wheel: usize,
    part: Part,
    /// Where it was pressed.
    from: Pos2,
    /// What the part held then: the hue and the chroma, or the arc's value first.
    start: [f32; 2],
    /// What it reported last, none until it moves anything.
    last: Option<[f32; 2]>,
}

impl Drag {
    /// What the part holds with the pointer at `at`, the wheels drawn at `scale`.
    fn at(&self, at: Pos2, scale: f32) -> [f32; 2] {
        let moved = (at - self.from) / scale;
        let [first, second] = self.start;
        // The arcs follow the pointer's height, the arc's own height their whole span.
        let rise = -moved.y / arc_height();
        match self.part {
            Part::Point => {
                let start = polar(second * REACH, first + TURN);
                let point = start + vec2(moved.x, -moved.y);
                let length = point.length();
                let hue = if length < 1e-3 {
                    first
                } else {
                    (point.y.atan2(point.x).to_degrees() - TURN).rem_euclid(360.0)
                };
                [hue, (length / REACH).min(1.0)]
            }
            Part::Chroma => [(first + rise).clamp(0.0, 1.0), 0.0],
            Part::Luminance => [(first + 2.0 * rise).clamp(-1.0, 1.0), 0.0],
        }
    }

    /// The action reporting `values`.
    fn action(&self, [first, second]: [f32; 2], done: bool) -> ColourWheelsAction {
        let wheel = self.wheel;
        match self.part {
            Part::Point => ColourWheelsAction::Point {
                wheel,
                hue: first,
                chroma: second,
                done,
            },
            Part::Chroma => ColourWheelsAction::Chroma {
                wheel,
                chroma: first,
                done,
            },
            Part::Luminance => ColourWheelsAction::Luminance {
                wheel,
                luminance: first,
                done,
            },
        }
    }
}

impl<'a> ColourWheels<'a> {
    /// `name` is the wheels' full, translated name, unique in its tool ("Colour balance,
    /// colour wheels"): what screen readers say, and its id. `wheels` are drawn two by two
    /// in their order, `selected` the one underlined.
    pub fn new(name: &'a str, wheels: &'a [ColourWheel<'a>; 4], selected: usize) -> Self {
        ColourWheels {
            name,
            wheels,
            selected,
            ring: &[],
            enabled: true,
        }
    }

    /// The hue ring's colours, evenly spaced round the hues from 0°; plain without.
    pub fn ring(mut self, colours: &'a [Color32]) -> Self {
        self.ring = colours;
        self
    }

    /// Disabled wheels are dimmed and take no input.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Shows the wheels across the width the row has and reports what the user did to
    /// them this frame: a selection, and a part's move.
    pub fn show(self, ui: &mut Ui) -> Vec<ColourWheelsAction> {
        let t = theme(ui.ctx());
        let tr = translator(ui.ctx());
        let scale = ui.available_width() / WIDTH;
        let (outer, _) = ui.allocate_exact_size(vec2(WIDTH, HEIGHT) * scale, Sense::hover());
        let id = ui.make_persistent_id(self.name);
        let group = ui.interact(outer, id, Sense::hover());
        let keys = tr.text("colour-wheels-keys");
        group.widget_info(|| WidgetInfo::labeled(Role::RadioGroup, self.enabled, self.name));
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_description(keys));
        let centre = |k: usize| outer.min + Vec2::from(CENTRES[k]) * scale;
        let half = vec2(WIDTH, HEIGHT) * scale / 2.0;
        let cell = |k: usize| {
            let corner = outer.min + vec2((k % 2) as f32 * half.x, (k / 2) as f32 * half.y);
            Rect::from_min_size(corner, half)
        };

        let drag_id = id.with("drag");
        let mut drag: Option<Drag> = ui.data(|d| d.get_temp(drag_id));
        let mut actions = Vec::new();
        let sense = if self.enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let tip = tr.text("colour-wheels-tip");
        let wheels_ui = ui.new_child(UiBuilder::new().max_rect(outer).accessibility_parent(id));
        let mut focused = None;
        for (k, wheel) in self.wheels.iter().enumerate() {
            let response = wheels_ui.interact(cell(k), id.with(k), sense);
            touch::disabled(&response, !self.enabled);
            let on = k == self.selected;
            response.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, self.enabled, on, wheel.name)
            });
            if response.has_focus() {
                focused = Some(k);
            }
            let pressed = self.enabled
                && response.is_pointer_button_down_on()
                && ui.input(|i| i.pointer.primary_pressed());
            if pressed {
                response.request_focus();
                let from = ui
                    .input(|i| i.pointer.press_origin())
                    .unwrap_or(outer.center());
                drag = hit(centre(k), from, scale).map(|part| Drag {
                    wheel: k,
                    part,
                    from,
                    start: match part {
                        Part::Point => [wheel.hue, wheel.chroma.clamp(0.0, 1.0)],
                        Part::Chroma => [wheel.chroma.clamp(0.0, 1.0), 0.0],
                        Part::Luminance => [wheel.luminance.clamp(-1.0, 1.0), 0.0],
                    },
                    last: None,
                });
            }
            if (pressed || response.clicked())
                && !on
                && !actions.contains(&ColourWheelsAction::Select(k))
            {
                actions.push(ColourWheelsAction::Select(k));
            }
            // A double-click resets the wheel and ends the drag its second press began, so a
            // slip of the pointer between press and release moves nothing back.
            if self.enabled && response.double_clicked() {
                drag = None;
                actions.push(ColourWheelsAction::Reset(k));
            }
            response.tip(tip.as_str());
        }

        // The drag follows the pointer while the button is down, and ends on release.
        if let Some(held) = drag.as_mut() {
            let (down, at) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
            // Nothing moves until the pointer leaves where it was pressed: the values it
            // started from come back off by a rounding through the wheel's angle.
            let now = (at.filter(|&at| held.last.is_some() || at != held.from))
                .map(|at| held.at(at, scale));
            let moved = now.filter(|&now| held.last != Some(now));
            if let Some(now) = moved {
                held.last = Some(now);
            }
            if !self.enabled {
                drag = None;
            } else if down {
                actions.extend(moved.map(|now| held.action(now, false)));
            } else {
                actions.extend(held.last.map(|last| held.action(last, true)));
                drag = None;
            }
        }
        match drag {
            Some(held) => ui.data_mut(|d| {
                d.insert_temp(drag_id, held);
            }),
            None => ui.data_mut(|d| d.remove::<Drag>(drag_id)),
        }
        if !actions.is_empty() {
            // The caller applies what the wheels reported; draw it on the next frame.
            ui.ctx().request_repaint();
        }

        if ui.is_rect_visible(outer) {
            let painter = ui.painter_at(outer);
            let fade = |c: Color32| {
                if self.enabled {
                    c
                } else {
                    c.gamma_multiply(DISABLED)
                }
            };
            for (k, wheel) in self.wheels.iter().enumerate() {
                let drawn = Drawn {
                    painter: &painter,
                    theme: &t,
                    centre: centre(k),
                    scale,
                    fade: &fade,
                };
                drawn.ring(self.ring);
                drawn.wheel(wheel);
                drawn.name(wheel.name, k == self.selected);
                if focused == Some(k) {
                    focus_ring(&painter, cell(k).shrink(2.0), &t);
                }
            }
        }
        actions
    }
}

/// What a press at `at` takes on the wheel centred at `centre`, drawn at `scale`: an arc
/// within [`ARC_HOLD`] of it, or the point from anywhere inside the ring; none elsewhere in
/// the wheel's cell, which only selects it.
fn hit(centre: Pos2, at: Pos2, scale: f32) -> Option<Part> {
    let off = (at - centre) / scale;
    let distance = off.length();
    let degrees = (-off.y).atan2(off.x).to_degrees();
    let within = |(a, b): (f32, f32), d: f32| (a.min(b)..=a.max(b)).contains(&d);
    if (distance - ARC).abs() <= ARC_HOLD {
        if within(CHROMA_ARC, degrees.rem_euclid(360.0)) {
            return Some(Part::Chroma);
        }
        if within(LUMINANCE_ARC, degrees) {
            return Some(Part::Luminance);
        }
    }
    (distance <= RING + LINE).then_some(Part::Point)
}

/// The height of an arc from its foot to its top, in the board's units: a drag over it
/// moves the arc's value across its whole span.
fn arc_height() -> f32 {
    2.0 * ARC * (CHROMA_ARC.0 - 180.0).to_radians().sin()
}

/// The point `radius` from the origin at `degrees` counter-clockwise from the right, y up.
fn polar(radius: f32, degrees: f32) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    vec2(radius * cos, radius * sin)
}

/// The colour at `place`, from 0 to 1, of a gradient's `stops`; none without any.
fn along(stops: &[(f32, Color32)], place: f32) -> Option<Color32> {
    let after = stops.partition_point(|&(at, _)| at < place);
    match (after.checked_sub(1).map(|i| stops[i]), stops.get(after)) {
        (Some((a, from)), Some(&(b, to))) if b > a => {
            Some(from.lerp_to_gamma(to, (place - a) / (b - a)))
        }
        (Some((_, colour)), _) | (None, Some(&(_, colour))) => Some(colour),
        (None, None) => None,
    }
}

/// The colour of the hue `degrees` on a ring of `colours` evenly spaced from 0°.
fn ring_colour(colours: &[Color32], degrees: f32) -> Option<Color32> {
    let n = colours.len();
    let place = degrees.rem_euclid(360.0) / 360.0 * n as f32;
    let i = (place.floor() as usize).min(n.checked_sub(1)?);
    Some(colours[i].lerp_to_gamma(colours[(i + 1) % n], place - i as f32))
}

/// The angle of `at` around `centre` on the screen, in degrees counter-clockwise from the
/// right, as [`polar`] gives them.
fn angle(centre: Pos2, at: Pos2) -> f32 {
    (centre.y - at.y).atan2(at.x - centre.x).to_degrees()
}

/// Where the angle `degrees` lies along an arc's `span`, from 0 at its start to 1 at its
/// end, whichever way round it runs.
fn place(span: (f32, f32), degrees: f32) -> f32 {
    let turned = (degrees - span.0 + 180.0).rem_euclid(360.0) - 180.0;
    (turned / (span.1 - span.0)).clamp(0.0, 1.0)
}

/// One wheel's painter, where it lies and its scale.
struct Drawn<'p> {
    painter: &'p Painter,
    theme: &'p Theme,
    centre: Pos2,
    scale: f32,
    fade: &'p dyn Fn(Color32) -> Color32,
}

impl Drawn<'_> {
    /// The point on the wheel `radius` from its centre at `degrees`, in the board's units.
    fn at(&self, radius: f32, degrees: f32) -> Pos2 {
        let v = polar(radius, degrees);
        self.centre + vec2(v.x, -v.y) * self.scale
    }

    /// The points of the arc of `radius` from `from` to `to` degrees, [`SPACING`] pixels
    /// apart or closer.
    fn points(&self, radius: f32, (from, to): (f32, f32)) -> Vec<Pos2> {
        let pixels = radius * self.scale * self.painter.pixels_per_point();
        let steps = ((to - from).abs().to_radians() * pixels / SPACING)
            .ceil()
            .max(1.0) as usize;
        (0..=steps)
            .map(|s| self.at(radius, from + (to - from) * s as f32 / steps as f32))
            .collect()
    }

    /// A line from `a` to `b` with round ends, `width` wide.
    fn capped(&self, a: Pos2, b: Pos2, width: f32, colour: Color32) {
        let colour = (self.fade)(colour);
        self.painter
            .line_segment([a, b], Stroke::new(width * self.scale, colour));
        for end in [a, b] {
            self.painter
                .circle_filled(end, width * self.scale / 2.0, colour);
        }
    }

    /// The hue ring, a slider track thick: one closed stroke whose colour follows each
    /// point's hue, so it blends smoothly between the colours and its edges are smoothed as
    /// every stroke's; plain without colours.
    fn ring(&self, colours: &[Color32]) {
        let width = self.theme.shape.track * self.scale;
        if colours.is_empty() {
            let stroke = Stroke::new(width, (self.fade)(self.theme.colors.divider));
            self.painter
                .circle_stroke(self.centre, RING * self.scale, stroke);
            return;
        }
        let colours: Vec<Color32> = colours.iter().map(|&c| (self.fade)(c)).collect();
        let centre = self.centre;
        let stroke = PathStroke::new_uv(width, move |_, at| {
            ring_colour(&colours, angle(centre, at) - TURN).unwrap_or(Color32::TRANSPARENT)
        });
        let mut points = self.points(RING, (0.0, 360.0));
        points.pop();
        self.painter.add(PathShape::closed_line(points, stroke));
    }

    /// An arc over `span` in `stops`' colours along it, one stroke blending smoothly
    /// between them, its ends round.
    fn ramp(&self, span: (f32, f32), stops: &[(f32, Color32)]) {
        let plain = (self.fade)(self.theme.colors.divider);
        let stops: Vec<(f32, Color32)> =
            stops.iter().map(|&(at, c)| (at, (self.fade)(c))).collect();
        let colour = move |place: f32| along(&stops, place).unwrap_or(plain);
        let ends = [(span.0, colour(0.0)), (span.1, colour(1.0))];
        let centre = self.centre;
        let stroke = PathStroke::new_uv(LINE * self.scale, move |_, at| {
            colour(place(span, angle(centre, at)))
        });
        self.painter
            .add(PathShape::line(self.points(ARC, span), stroke));
        for (end, colour) in ends {
            self.painter
                .circle_filled(self.at(ARC, end), LINE * self.scale / 2.0, colour);
        }
    }

    /// A radial tick across the arc at `degrees`: light over a dark edge.
    fn tick(&self, degrees: f32) {
        let (inner, outer) = (self.at(ARC - TICK, degrees), self.at(ARC + TICK, degrees));
        let t = self.theme;
        self.capped(inner, outer, TICK_EDGE, t.colors.sunken);
        self.capped(inner, outer, TICK_WIDTH, t.colors.text_strong);
    }

    /// The arcs with their ticks, and the point.
    fn wheel(&self, wheel: &ColourWheel) {
        let finite = |v: f32, low: f32, high: f32| {
            if v.is_finite() {
                v.clamp(low, high)
            } else {
                0.0
            }
        };
        let chroma = finite(wheel.chroma, 0.0, 1.0);
        let luminance = finite(wheel.luminance, -1.0, 1.0);
        let hue = finite(wheel.hue, f32::MIN, f32::MAX);
        self.ramp(CHROMA_ARC, wheel.chroma_arc);
        self.ramp(LUMINANCE_ARC, wheel.luminance_arc);
        let lerp = |(a, b): (f32, f32), t: f32| a + (b - a) * t;
        self.tick(lerp(CHROMA_ARC, chroma));
        self.tick(lerp(LUMINANCE_ARC, (luminance + 1.0) / 2.0));
        // The centre, where there is no chroma, marked whatever the point holds.
        let muted = (self.fade)(self.theme.colors.text_secondary);
        self.painter
            .circle_filled(self.centre, DOT * self.scale, muted);
        let point = self.at(chroma * REACH, hue + TURN);
        let colour = (self.fade)(self.theme.colors.text_strong);
        self.painter.circle_stroke(
            point,
            POINT * self.scale,
            Stroke::new(POINT_LINE * self.scale, colour),
        );
        if chroma == 0.0 {
            self.painter.circle_filled(point, DOT * self.scale, colour);
        }
    }

    /// The wheel's name over it, SemiBold and underlined in the accent while selected.
    fn name(&self, name: &str, selected: bool) {
        let t = self.theme;
        let (family, colour) = if selected {
            (fonts::SEMIBOLD, t.colors.text_strong)
        } else {
            (fonts::MEDIUM, t.colors.text_secondary)
        };
        let font = FontId::new(t.text.small, FontFamily::Name(family.into()));
        let galley = (self.painter).layout_no_wrap(name.to_owned(), font, (self.fade)(colour));
        let baseline = self.centre.y - NAME * self.scale;
        let size = galley.size();
        // The text's baseline about four fifths down its line, as the board sets it.
        let top_left = pos2(self.centre.x - size.x / 2.0, baseline - size.y * 0.8);
        self.painter.galley(top_left, galley, colour);
        if selected {
            let half = size.x / 2.0 + t.spacing.xs;
            let y = baseline + UNDER_NAME * self.scale;
            self.painter.line_segment(
                [pos2(self.centre.x - half, y), pos2(self.centre.x + half, y)],
                Stroke::new(UNDERLINE * self.scale, (self.fade)(t.colors.accent)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A press on each part of a wheel takes it: the arcs at their radius on their sides,
    /// the point anywhere inside the ring, and nothing between the arcs above and below.
    #[test]
    fn a_press_takes_the_part_under_it() {
        let centre = pos2(100.0, 100.0);
        let at = |radius: f32, degrees: f32| {
            let v = polar(radius, degrees);
            centre + vec2(v.x, -v.y)
        };
        for (pressed, part) in [
            (at(ARC, 180.0), Some(Part::Chroma)),
            (at(ARC + 5.0, 130.0), Some(Part::Chroma)),
            (at(ARC, 0.0), Some(Part::Luminance)),
            (at(ARC - 5.0, -50.0), Some(Part::Luminance)),
            (centre, Some(Part::Point)),
            (at(RING, 90.0), Some(Part::Point)),
            (at(ARC, 90.0), None),
            (at(ARC, 270.0), None),
            (at(ARC + 20.0, 0.0), None),
        ] {
            assert_eq!(hit(centre, pressed, 1.0), part, "{pressed:?}");
        }
    }

    /// A drag of the point moves it with the pointer from where it was; an arc's moves its
    /// value with the pointer's height, its own height its whole span, held in its range.
    #[test]
    fn a_drag_moves_its_part_with_the_pointer() {
        let from = pos2(50.0, 50.0);
        let drag = |part, start| Drag {
            wheel: 1,
            part,
            from,
            start,
            last: None,
        };
        // From the centre straight right: the hue at the right, turned back, half chroma.
        let point = drag(Part::Point, [90.0, 0.0]).at(from + vec2(REACH / 2.0, 0.0), 1.0);
        assert!((point[0] - (360.0 - TURN)).abs() < 1e-3, "{point:?}");
        assert!((point[1] - 0.5).abs() < 1e-5, "{point:?}");
        // Staying where it is keeps its hue.
        assert_eq!(drag(Part::Point, [90.0, 0.0]).at(from, 1.0), [90.0, 0.0]);
        // Twice the scale halves the move.
        let up = from - vec2(0.0, arc_height() / 2.0);
        assert!((drag(Part::Chroma, [0.25, 0.0]).at(up, 2.0)[0] - 0.5).abs() < 1e-5);
        assert_eq!(drag(Part::Chroma, [0.75, 0.0]).at(up, 1.0)[0], 1.0);
        assert!((drag(Part::Luminance, [-0.5, 0.0]).at(up, 1.0)[0] - 0.5).abs() < 1e-5);
    }

    #[test]
    fn colours_blend_between_their_stops() {
        let (black, white) = (Color32::BLACK, Color32::WHITE);
        let stops = [(0.0, black), (1.0, white)];
        assert_eq!(along(&stops, 0.0), Some(black));
        assert_eq!(along(&stops, 1.0), Some(white));
        assert_eq!(along(&stops, 2.0), Some(white));
        assert_eq!(along(&[], 0.5), None);
        assert_eq!(ring_colour(&[black, white], 0.0), Some(black));
        assert_eq!(ring_colour(&[black, white], 180.0), Some(white));
        assert_eq!(ring_colour(&[black, white], 360.0), Some(black));
        assert_eq!(ring_colour(&[], 10.0), None);
    }

    #[test]
    fn a_point_on_an_arc_gives_its_place_along_it() {
        let centre = pos2(10.0, 10.0);
        let on = |degrees: f32| {
            let v = polar(5.0, degrees);
            centre + vec2(v.x, -v.y)
        };
        // Chroma's arc runs clockwise across the left, through ±180°; luminance's
        // counter-clockwise across the right, through 0°.
        for (span, degrees, expected) in [
            (CHROMA_ARC, 235.0, 0.0),
            (CHROMA_ARC, 180.0, 0.5),
            (CHROMA_ARC, 125.0, 1.0),
            (LUMINANCE_ARC, -55.0, 0.0),
            (LUMINANCE_ARC, 0.0, 0.5),
            (LUMINANCE_ARC, 55.0, 1.0),
            (LUMINANCE_ARC, 90.0, 1.0),
        ] {
            let found = place(span, angle(centre, on(degrees)));
            assert!(
                (found - expected).abs() < 1e-4,
                "{span:?} at {degrees}°: {found}"
            );
        }
    }
}
