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

//! The slider popup, darktable's fine control (`docs/gui.md`, The slider popup; decision
//! 42): a square over the slider's row with its label line and track exactly on the
//! row's, and below them darktable's fan, a line for each `scale` of the track, the
//! pointer's precision growing with the square of its depth under the track
//! (`_slider_get_line_offset`, `_slider_draw_line`, `_window_motion_notify`).
//!
//! Positions here are fractions of the track, 0 to 1, along its curve, as darktable's
//! `pos`; the pure functions work in points relative to the popup's content, whose top
//! left is the row's.

use egui::accesskit::Role;
use egui::{
    Align2, Area, Context, Event, FontId, Frame, Id, Key, Order, PointerButton, Pos2, Rangef, Rect,
    Sense, Shape, Stroke, Vec2, WidgetInfo, pos2, vec2,
};

use super::Answer;
use crate::components::{Line as TrackLine, SliderCurve, Track, marker, paint_line, written};
use crate::{Theme, theme, translator};

/// How far the pointer may leave the popup before it cancels, in points; with a button
/// held (`_window_motion_notify`).
const LEAVES: f32 = 50.0;
const LEAVES_HELD: f32 = 400.0;
/// The most points a fan line is drawn through, darktable's `steps`.
const SEGMENTS: usize = 64;

/// What a slider row hands the popup: plain data.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// The row's rectangle, in points: the popup's content starts at its top left, and its
    /// label line and track lie on the row's.
    pub row: Rect,
    /// The row's label's rectangle, the value's, the track's strip and its line.
    pub label: Rect,
    pub value_at: Rect,
    pub strip: Rect,
    pub line: Rect,
    /// The row's short label, translated, and its full name for screen readers.
    pub text: String,
    pub name: String,
    /// The value it opens with, the span the track shows and the range a value may hold.
    pub value: f64,
    pub low: f64,
    pub high: f64,
    pub min: f64,
    pub max: f64,
    pub decimals: usize,
    pub step: f64,
    /// The message that places the unit, `unit-ev-value`, if it has one.
    pub unit: Option<String>,
    /// A sign shows before the value, the range spanning zero.
    pub signed: bool,
    pub track: Track,
    pub fill: bool,
    pub curve: SliderCurve,
    /// Opened by a key or a screen reader, not the pointer: the pointer cancels it only
    /// once it has entered it.
    pub keyboard: bool,
}

/// Where things are, in points from the popup's content's top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    /// The content's side: its width, as the row's, and its height.
    pub width: f32,
    /// Where the label line and the track end, and the fan begins.
    pub top: f32,
    /// Where the marker's centre runs along the track.
    pub travel: Rangef,
}

impl Geometry {
    fn of(spec: &Spec, ctx: &Context) -> Geometry {
        let t = theme(ctx);
        let strip = spec.strip.translate(-spec.row.min.to_vec2());
        Geometry {
            width: spec.row.width(),
            top: spec.row.height(),
            travel: marker(ctx).travel(strip.x_range(), &t.sizes),
        }
    }

    /// Where a position along the track is, as a fraction of the content's width.
    fn fraction(&self, position: f32) -> f32 {
        (self.travel.min + position * self.travel.span()) / self.width
    }
}

/// A line of the fan, from the track down to the bottom, in points, and how opaque.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub points: Vec<Pos2>,
    pub opacity: f32,
}

/// One scale of the track, darktable's: five of the last decimal's units of the span
/// shown.
pub fn scale(spec: &Spec) -> f32 {
    let span = (spec.high - spec.low).abs().max(f64::EPSILON);
    (5.0 * 10f64.powi(-(spec.decimals as i32)) / span) as f32
}

/// The line through `grid`, a position along the track, as `_slider_draw_line` draws it for
/// a fan opened at `opened`: from the track down, curving to where the full width spans
/// five of the last decimal's units either side of `opened`.
fn line_through(geometry: &Geometry, opened: f32, grid: f32, scale: f32, height: f32) -> Vec<Pos2> {
    let off = grid - opened;
    let width = geometry.width;
    let top_x = geometry.fraction(grid);
    let mut points = Vec::with_capacity(SEGMENTS + 1);
    points.push(pos2(width * top_x, geometry.top * 0.7));
    points.push(pos2(width * top_x, geometry.top));
    for j in 1..SEGMENTS {
        let y = j as f32 / (SEGMENTS as f32 - 1.0);
        let x = y * y * 0.5 * (1.0 + off / scale) + (1.0 - y * y) * top_x;
        points.push(pos2(x * width, geometry.top + y * (height - geometry.top)));
    }
    points
}

/// The faintest line the fan draws: a line under 1/16 as opaque is no more than a rounding
/// of the graphics card's blending, which differs from one card to the next.
const FAINTEST: f32 = 1.0 / 16.0;

/// The fan opened at `opened`: a line every `scale` of the track, each as opaque as the
/// scale is long against its distance from `opened`, the lines fainter than `FAINTEST`
/// left out, so at most 33.
pub fn fan(geometry: &Geometry, opened: f32, scale: f32) -> Vec<Line> {
    if scale <= 0.0 || !scale.is_finite() {
        return Vec::new();
    }
    let count = (1.0 / scale) as usize;
    (0..count)
        .filter_map(|k| {
            let grid = k as f32 * scale;
            let opacity = (scale / (grid - opened).abs()).min(1.0);
            (opacity >= FAINTEST).then(|| Line {
                points: line_through(geometry, opened, grid, scale, geometry.width),
                opacity,
            })
        })
        .collect()
}

/// How far along the track, from `opened`, a pointer at `at` puts the value: over the
/// label line and the track one to one, below them with the precision growing with the
/// square of the depth, darktable's `_slider_get_line_offset`, held to the track.
pub fn offset_at(geometry: &Geometry, opened: f32, scale: f32, at: Vec2) -> f32 {
    let width = geometry.width;
    let travel = geometry.travel;
    let mut offset = if travel.span() > 0.0 {
        ((at.x - travel.min) / travel.span()) - opened
    } else {
        0.5 - opened
    };
    if at.y > geometry.top {
        // The fan's rescaled depth, 0 under the track to 1 at the bottom, in the width's
        // fractions, which is where the lines run.
        let y = (at.y - geometry.top) / (geometry.width - geometry.top);
        let here = geometry.fraction(opened);
        let scale_x = scale * travel.span() / width;
        let off = (at.x / width - y * y * 0.5 - (1.0 - y * y) * here)
            / (0.5 * y * y / scale_x + (1.0 - y * y));
        offset = off * width / travel.span().max(f32::EPSILON);
    }
    (opened + offset).clamp(0.0, 1.0) - opened
}

/// The value a pointer at `at` gives a popup opened at position `opened`, rounded to the
/// decimals shown and held to the span.
pub fn value_at(spec: &Spec, geometry: &Geometry, opened: f32, at: Vec2) -> f64 {
    let position = opened + offset_at(geometry, opened, scale(spec), at);
    let fraction = f64::from(spec.curve.get(position));
    let digits = 10f64.powi(spec.decimals as i32);
    let value = spec.low + fraction * (spec.high - spec.low);
    ((value * digits).round() / digits).clamp(spec.low.min(spec.high), spec.low.max(spec.high))
}

/// Whether the pointer's offset from the line through the value, `now`, has crossed it
/// since `before`: the sign changed, but not by the jump past half the track a wrap makes,
/// darktable's `mouse_line_distance` test. A pointer that has not moved crosses nothing.
pub fn picks_up(before: f32, now: f32) -> bool {
    before != now && ((before * now <= 0.0) ^ ((before - now).abs() > 0.5))
}

/// Whether a pointer `outside` points beyond the popup cancels it: more than 50 points, or
/// 400 with a button held; a popup opened by keyboard only once the pointer has `entered`
/// it.
pub fn cancels(outside: f32, button_held: bool, entered: bool, keyboard: bool) -> bool {
    if keyboard && !entered {
        return false;
    }
    outside > if button_held { LEAVES_HELD } else { LEAVES }
}

/// Where the popup's content goes: the row's top left, moved up as far as it needs for
/// the popup, its padding round it, to stay whole in `window`.
pub fn place(row: Rect, padding: f32, window: Rect) -> Rect {
    let side = row.width();
    let mut content = Rect::from_min_size(row.min, vec2(side, side));
    let over = content.bottom() + padding - window.bottom();
    if over > 0.0 {
        let room = (content.top() - padding - window.top()).max(0.0);
        content = content.translate(vec2(0.0, -over.min(room)));
    }
    content
}

/// How far `at` is outside `rect`, in points, 0 inside.
fn outside(rect: Rect, at: Pos2) -> f32 {
    let beyond = (rect.min - at).max(at - rect.max).max(Vec2::ZERO);
    beyond.length()
}

/// The fraction of the span from `low` to `high` that `value` lies at, held to it.
fn fraction(value: f64, low: f64, high: f64) -> f32 {
    let span = (high - low).max(f64::EPSILON);
    ((value - low) / span).clamp(0.0, 1.0) as f32
}

/// The frame round the content: the menus' own, `spacing.s` of padding inside it.
fn frame_of(ctx: &Context) -> Frame {
    let t = theme(ctx);
    Frame::menu(&ctx.global_style())
        .corner_radius(t.shape.menu_radius)
        .inner_margin(t.spacing.s)
}

/// An open slider popup.
#[derive(Clone, Debug)]
pub struct State {
    spec: Spec,
    geometry: Geometry,
    /// The content, and the frame round it.
    content: Rect,
    frame: Rect,
    /// The position the fan opened at, and the value now.
    position: f32,
    value: f64,
    /// The last value reported live, which a change is reported against.
    reported: f64,
    /// The pointer's offset from the line through the value it opened with last frame,
    /// none before the first.
    line: Option<f32>,
    /// Half the marker's width, in the track's fractions: how near the line the pointer
    /// opening the popup counts as on it.
    reach: f32,
    /// Opened by the pointer on the marker, within `reach` of the line: its first move
    /// either way picks the value up (deviation 18).
    on_the_marker: bool,
    /// Whether the value follows the pointer: a button pressed, or the line crossed.
    active: bool,
    /// Whether the pointer has been inside, for a popup opened by keyboard.
    entered: bool,
    /// Whether the value ever changed, so a cancel has something to put back.
    moved: bool,
}

impl State {
    pub(super) fn new(spec: Spec, ctx: &Context) -> State {
        let margin = frame_of(ctx).total_margin();
        let geometry = Geometry::of(&spec, ctx);
        let padding = margin.left.max(margin.top);
        let content = place(spec.row, padding, ctx.content_rect());
        State {
            geometry,
            content,
            frame: content.expand(padding),
            position: spec.curve.set(fraction(spec.value, spec.low, spec.high)),
            value: spec.value,
            reported: spec.value,
            line: None,
            reach: marker(ctx).size(&theme(ctx).sizes).x
                / 2.0
                / geometry.travel.span().max(f32::EPSILON),
            on_the_marker: false,
            active: false,
            entered: false,
            moved: false,
            spec,
        }
    }

    pub(super) fn frame(&self) -> Rect {
        self.frame
    }

    /// Where the focus goes while it is open: its track, which screen readers hear.
    pub(super) fn track_id(id: Id) -> Id {
        id.with("slider-track")
    }

    /// What a key does, for now Enter, which closes keeping the value, and Escape, which
    /// puts the value it opened with back; the rest of the keys are taken and do nothing.
    pub(super) fn key(&self, key: Key) -> Option<Answer> {
        match key {
            Key::Enter => Some(self.kept()),
            Key::Escape => Some(self.cancelled()),
            _ => None,
        }
    }

    fn kept(&self) -> Answer {
        if self.moved {
            Answer::Set(self.value)
        } else {
            Answer::Dismissed
        }
    }

    fn cancelled(&self) -> Answer {
        if self.moved {
            Answer::Cancelled
        } else {
            Answer::Dismissed
        }
    }

    /// Draws the popup and takes in the frame's pointer: how it closes, if it does, and the
    /// value to report live, if it changed.
    pub(super) fn run(&mut self, ctx: &Context, id: Id) -> (Option<(Answer, bool)>, Option<f64>) {
        self.draw(ctx, id);
        let closing = self.point(ctx);
        let live = (closing.is_none() && self.value != self.reported).then_some(self.value);
        self.reported = live.unwrap_or(self.reported);
        (closing, live)
    }

    /// What the pointer did this frame. The press that opened the popup is over before it
    /// is drawn, and its release changes nothing until the value follows the pointer.
    ///
    /// The answer comes with whether the focus goes back to the row: not after a press
    /// outside or the pointer leaving, which leave it where the press puts it.
    fn point(&mut self, ctx: &Context) -> Option<(Answer, bool)> {
        let (events, latest, held) = ctx.input(|i| {
            (
                i.events.clone(),
                i.pointer.latest_pos(),
                i.pointer.primary_down(),
            )
        });
        for event in events {
            let Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } = event
            else {
                continue;
            };
            if pressed {
                // A press outside, or a right-click inside, cancels; a press inside sets
                // the value and takes the pointer's lead.
                if !self.frame.contains(pos) {
                    return Some((self.cancelled(), false));
                }
                if button == PointerButton::Secondary {
                    return Some((self.cancelled(), true));
                }
                if button == PointerButton::Primary {
                    self.active = true;
                    self.entered = true;
                    self.follow(pos);
                }
            } else if self.active && button != PointerButton::Middle {
                return Some((self.kept(), true));
            }
        }
        let at = latest?;
        if self.frame.contains(at) {
            self.entered = true;
        }
        if cancels(
            outside(self.frame, at),
            held,
            self.entered,
            self.spec.keyboard,
        ) {
            return Some((self.cancelled(), false));
        }
        // Opened by keyboard, the pointer moves nothing until it has come in.
        if self.spec.keyboard && !self.entered {
            return None;
        }
        let scale = scale(&self.spec);
        let off = offset_at(&self.geometry, self.position, scale, at - self.content.min);
        let picked = self
            .line
            .is_some_and(|before| picks_up(before, off) || (self.on_the_marker && before != off));
        if held || picked {
            self.active = true;
        }
        if self.line.is_none() {
            self.on_the_marker = !self.spec.keyboard && off.abs() <= self.reach;
        }
        self.line = Some(off);
        if self.active {
            self.follow(at);
        }
        None
    }

    /// The value for a pointer at `at`.
    fn follow(&mut self, at: Pos2) {
        let rel = at - self.content.min;
        let value = value_at(&self.spec, &self.geometry, self.position, rel);
        if value != self.value {
            self.value = value;
            self.moved = true;
        }
    }

    fn draw(&self, ctx: &Context, id: Id) {
        let t = theme(ctx);
        let frame = frame_of(ctx);
        let margin = frame.total_margin();
        let corner = self.content.min - vec2(margin.left, margin.top);
        let name = self.spec.name.clone();
        Area::new(id.with("slider"))
            .order(Order::Foreground)
            .fixed_pos(corner)
            .constrain(false)
            .role(Role::Group)
            .accessible_name(name)
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    let (content, _) = ui.allocate_exact_size(self.content.size(), Sense::hover());
                    self.paint(ui, id, &t, content);
                });
            });
    }

    /// The content's parts at `content`: the label and the value, the track and its
    /// handle as the row draws them, the span's ends, the fan and the value's own line.
    fn paint(&self, ui: &mut egui::Ui, id: Id, t: &Theme, content: Rect) {
        let tr = translator(ui.ctx());
        let spec = &self.spec;
        let by = content.min - spec.row.min;
        let painter = ui.painter().clone();
        let text = t.colors.text;
        // The label line: the label cut as the row's, the value at its end.
        let body = FontId::proportional(t.text.body);
        let label = painter.layout_job(crate::components::truncated(
            &spec.text,
            body,
            spec.label.width(),
            text,
        ));
        let at = spec.label.translate(by);
        painter.galley(
            pos2(at.left(), at.center().y - label.size().y / 2.0),
            label,
            text,
        );
        let small = FontId::proportional(t.text.small);
        let value = painter.layout_no_wrap(self.written(&tr, self.value), small.clone(), text);
        let end = spec.value_at.translate(by);
        let end = pos2(
            end.right() - crate::components::field_inset(t),
            end.center().y,
        );
        painter.galley(
            Align2::RIGHT_CENTER.anchor_size(end, value.size()).min,
            value,
            text,
        );
        // The track and its handle, the fill up to the value.
        let line = spec.line.translate(by);
        let strip = spec.strip.translate(by);
        let travel = marker(ui.ctx()).travel(strip.x_range(), &t.sizes);
        let shape = TrackLine {
            line,
            travel,
            track: &spec.track,
            fill: spec.fill,
            curve: spec.curve,
            enabled: true,
        };
        let span = (spec.low, spec.high);
        paint_line(&painter, t, &shape, span, self.value, |c| c);
        let track = ui.interact(strip, Self::track_id(id), Sense::drag());
        track.widget_info(|| WidgetInfo::slider(true, self.value, &spec.name));
        let place = spec.curve.set(fraction(self.value, spec.low, spec.high));
        let handle = pos2(travel.min + place * travel.span(), line.center().y);
        marker(ui.ctx()).paint(&painter, handle, &track, t, |c| c);
        // The span's two ends under the track.
        let ends = FontId::proportional(t.text.small);
        let (low, high) = (self.written(&tr, spec.low), self.written(&tr, spec.high));
        let under = content.min.y + self.geometry.top + t.spacing.xxs;
        let secondary = t.colors.text_secondary;
        painter.text(
            pos2(content.left(), under),
            Align2::LEFT_TOP,
            low,
            ends.clone(),
            secondary,
        );
        painter.text(
            pos2(content.right(), under),
            Align2::RIGHT_TOP,
            high,
            ends,
            secondary,
        );
        // The fan, under the track, and the line through the value, both cut at the
        // popup's edges as darktable's are by its window: the lines curve out past them
        // where the value is far from the one the popup opened at.
        let height = self.geometry.width;
        let fan_rect = Rect::from_min_max(content.min + vec2(0.0, self.geometry.top), content.max);
        let fanned = painter.with_clip_rect(fan_rect.intersect(painter.clip_rect()));
        let scale = scale(spec);
        for line in fan(&self.geometry, self.position, scale) {
            let points = line
                .points
                .iter()
                .map(|p| content.min + p.to_vec2())
                .collect();
            let stroke = Stroke::new(0.5, text.gamma_multiply(line.opacity));
            fanned.add(Shape::line(points, stroke));
        }
        let now = spec.curve.set(fraction(self.value, spec.low, spec.high));
        let through = line_through(&self.geometry, self.position, now, scale, height);
        let points = through.iter().map(|p| content.min + p.to_vec2()).collect();
        let within = painter.with_clip_rect(content.intersect(painter.clip_rect()));
        within.add(Shape::line(points, Stroke::new(2.0, text)));
    }

    /// `value` as the row writes it, with its unit.
    fn written(&self, tr: &crate::Translator, value: f64) -> String {
        written(
            tr,
            value,
            self.spec.decimals,
            self.spec.signed,
            self.spec.unit.as_deref(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(decimals: usize) -> Spec {
        let row = Rect::from_min_size(pos2(10.0, 10.0), vec2(240.0, 22.0));
        Spec {
            row,
            label: row,
            value_at: row,
            strip: row,
            line: row,
            text: String::new(),
            name: String::new(),
            value: 0.0,
            low: -4.0,
            high: 4.0,
            min: -4.0,
            max: 4.0,
            decimals,
            step: 0.01,
            unit: None,
            signed: true,
            track: Track::Plain,
            fill: false,
            curve: SliderCurve::Linear,
            keyboard: false,
        }
    }

    fn geometry() -> Geometry {
        Geometry {
            width: 240.0,
            top: 40.0,
            travel: Rangef::new(10.0, 230.0),
        }
    }

    #[test]
    fn the_scale_is_five_units_of_the_last_decimal_over_the_span() {
        assert!((scale(&spec(2)) - 0.05 / 8.0).abs() < 1e-7);
        assert!((scale(&spec(0)) - 5.0 / 8.0).abs() < 1e-7);
    }

    #[test]
    fn the_fan_has_a_line_every_scale_and_at_most_33() {
        // Three decimals: 1 / scale is 1600 lines, only those near the value are seen.
        let fine = scale(&spec(3));
        let lines = fan(&geometry(), 0.5, fine);
        assert!(lines.len() <= 33, "{}", lines.len());
        assert!(lines.len() > 25, "{}", lines.len());
        // Coarse, every line shows: one for each scale of the span.
        let coarse = scale(&spec(0));
        assert_eq!(fan(&geometry(), 0.5, coarse).len(), (1.0 / coarse) as usize);
        for line in &lines {
            assert!(line.opacity > 0.0 && line.opacity <= 1.0);
            assert_eq!(line.points.len(), SEGMENTS + 1);
        }
    }

    #[test]
    fn above_the_fan_the_value_follows_the_pointer_one_to_one() {
        let g = geometry();
        let at = vec2(10.0 + 0.75 * 220.0, 20.0);
        assert!((offset_at(&g, 0.5, scale(&spec(2)), at) - 0.25).abs() < 1e-5);
    }

    #[test]
    fn lower_down_the_same_move_changes_the_value_less() {
        let g = geometry();
        let s = scale(&spec(2));
        let shallow = offset_at(&g, 0.5, s, vec2(g.fraction(0.5) * g.width + 30.0, 60.0));
        let deep = offset_at(&g, 0.5, s, vec2(g.fraction(0.5) * g.width + 30.0, 220.0));
        assert!(shallow > deep && deep > 0.0, "{shallow} {deep}");
    }

    #[test]
    fn a_value_is_rounded_to_the_decimals_and_held_to_the_span() {
        let s = spec(2);
        let g = geometry();
        let far = value_at(&s, &g, 0.5, vec2(2000.0, 20.0));
        assert_eq!(far, 4.0);
        let rounded = value_at(&s, &g, 0.5, vec2(10.0 + 0.7123 * 220.0, 20.0));
        assert_eq!(rounded, (rounded * 100.0).round() / 100.0);
    }

    #[test]
    fn a_line_is_picked_up_where_the_pointer_crosses_it() {
        assert!(!picks_up(0.1, 0.2));
        // A pointer that has not moved crosses nothing, on the line or off it.
        assert!(!picks_up(0.0, 0.0));
        assert!(!picks_up(-0.1, -0.1));
        assert!(picks_up(0.1, -0.1));
        // A jump past half the track is a wrap, not a crossing.
        assert!(!picks_up(0.4, -0.4));
    }

    #[test]
    fn the_pointer_leaves_at_50_points_or_400_with_a_button_held() {
        assert!(!cancels(49.0, false, true, false));
        assert!(cancels(51.0, false, true, false));
        assert!(!cancels(399.0, true, true, false));
        assert!(cancels(401.0, true, true, false));
        // Opened by keyboard, the pointer cancels nothing before it has come in.
        assert!(!cancels(500.0, false, false, true));
        assert!(cancels(500.0, false, true, true));
    }

    #[test]
    fn the_popup_moves_up_to_stay_in_the_window_as_far_as_there_is_room() {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
        let row = Rect::from_min_size(pos2(20.0, 270.0), vec2(200.0, 22.0));
        let placed = place(row, 4.0, window);
        assert_eq!(placed.size(), vec2(200.0, 200.0));
        assert!(placed.bottom() + 4.0 <= window.bottom() + 0.01);
        let high = Rect::from_min_size(pos2(20.0, 20.0), vec2(200.0, 22.0));
        assert_eq!(place(high, 4.0, window).min, high.min);
        // Taller than the window: as far up as there is room.
        let tall = Rect::from_min_size(pos2(20.0, 100.0), vec2(500.0, 22.0));
        assert!(place(tall, 4.0, window).top() >= window.top() + 4.0 - 0.01);
    }
}
