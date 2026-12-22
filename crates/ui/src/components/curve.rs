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

//! The curve: points on a square plot, the curve through them, and black and white point
//! handles under it. Curves draws its curves with it; the tone equalizer's and
//! the colour equalizer's graphs are widgets of their own, `Equalizer` and `HueCurve`.
//!
//! It knows nothing of splines or of what the axes measure. It is given the points, x and y
//! from 0 to 1 in increasing x, and the curve to draw, as samples or as a function to
//! sample; without either it joins the points with straight lines. An axis may place its
//! values on a logarithmic or another scale, for display only: the points and what the
//! curve reports stay in the caller's values.
//!
//! - **Pointer:** pressing on the curve adds a point on it, and pressing on empty space
//!   adds one there; either can be dragged at once. Dragging a point moves it, kept between
//!   its neighbours; a double-click or a right-click removes it, and so does letting it go on
//!   an end point or past it. The first and last points stay, unless the handles are the
//!   curve's ends; where they are the ends at the corners ([`Curve::corners`]), a
//!   double-click, a right-click or Delete puts one back at its corner.
//! - **Keys:** Tab focuses the plot. Page Up and Page Down choose the previous and the next
//!   point, Home and End the first and the last. The arrow keys move the chosen point, by a
//!   hundredth of the plot unless the caller sets the step (Shift ten steps, Ctrl a tenth,
//!   Option on the Mac), each press with the modifiers it came with and kept within the
//!   plot and its neighbours before the next. Insert or + adds a point midway to the next
//!   one, Delete removes the chosen one, and Shift with Delete removes them all: it resets
//!   the curve. Other keys with Ctrl, and the arrows with another of the app's modifiers,
//!   are left to the app, and only moves repeat while a key is held.
//! - **Handles:** black and white points under the plot, either levels that move on their
//!   own ([`Curve::levels`]) or the curve's own ends ([`Curve::ends`]). Each is a slider of
//!   its own, after the plot in the focus order, with the slider row's keys; a double-click
//!   or Delete puts it back at its end.
//!
//! - **Histograms** behind the curve, faint: one in grey ([`Curve::histogram`]), or several,
//!   each in its colour, the grey or a channel's as the scopes draw it, sharing one scale
//!   so they compare ([`Curve::histograms`]), as Curves draws a tab's.
//! - **A reading** ([`Curve::reading`]), as Curves' pickers give one: its darkest to
//!   brightest inputs shaded in the accent, a dashed accent line at its average; and the
//!   point it chose ([`Curve::choose`]) chosen, shown so while it is given, and for the
//!   keys once the plot has focus.
//!
//! A drag reports every change and once more, marked done, on release, so history merges
//! it into one step. It reports the point at hand too ([`Curve::show_at`]), whose input
//! and output the caller's readout shows: the point dragged or under the pointer, else the
//! chosen one while it has focus or a pick's choice holds.

use egui::accesskit::{Action, ActionData};
use egui::epaint::Mesh;
use egui::os::OperatingSystem;
use egui::{
    Color32, Event, EventFilter, Id, InputState, Key, Pos2, Rect, Response, Role, Sense, Shape,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use super::histogram::{Scale, bars};
use super::steps::take_presses;
use super::wheel::key_scale;
use super::{CurvePoint, focus_ring, keep_keys, marker, under_pointer};
use crate::i18n::Args;
use crate::touch;
use crate::{Translator, theme, translator};

/// How close in x two points may come: darktable's rgbcurve keeps its nodes this far apart
/// (`DT_IOP_RGBCURVE_MIN_X_DISTANCE`). Handles that are the curve's ends keep it too.
const MIN_GAP: f32 = 0.0025;
/// How close levels' black and white points may come. darktable's rgblevels keeps each 0.05
/// from its grey point, which lies between them; with no grey point, they keep 0.05 apart.
const LEVELS_GAP: f32 = 0.05;
/// One key press, unless the caller sets it: a hundredth of the plot.
const STEP: f32 = 0.01;
/// Page Up and Page Down on a handle: ten steps, as on a slider.
const PAGE: f32 = 10.0;
/// How far from a point, or from the curve, a press still takes it.
const HIT: f32 = 8.0;
/// The strip under the plot that holds the handles: the marker, the slider row's, at the
/// theme's size, a point under its top and two over its foot, 14 points for Standard's
/// 11-point marker.
const HANDLE_ABOVE: f32 = 1.0;
const HANDLE_BELOW: f32 = 2.0;
/// How faint the grey histogram is: a share of the secondary text's colour.
const HISTOGRAM_OPACITY: f32 = 0.12;
/// How faint a channel's histogram is: a share of its colour, the scopes'. darktable's
/// rgb curve paints its histograms at 0.2 (`rgbcurve.c`, `cairo_paint_with_alpha`); on
/// the snapshots of Curves' tabs (`curve-histograms-*`), in both themes, the channels read
/// apart and over the grey there, and the curve, its points and the grid stay on top.
const CHANNEL_OPACITY: f32 = 0.2;
/// How dim a disabled curve is, as a disabled slider row.
const DISABLED: f32 = 0.6;
/// How strong a reading's shading is: a share of the accent.
const READING_OPACITY: f32 = 0.18;
/// How far a point the caller added may sit from where it was asked for (the caller may
/// round it), and for how many frames the curve looks for it.
const ADDED_WITHIN: f32 = 1e-3;
/// How close to an end, as a share of the plot's width, a point released counts as on it,
/// which removes the point.
const END_NEAR: f32 = 1e-3;
const ADDED_FRAMES: u8 = 8;

/// A histogram's colour behind the curve ([`Curve::histograms`]): the theme's grey, as
/// [`Curve::histogram`] draws, or a channel's, the scopes' own, which no theme changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistogramInk {
    Grey,
    Red,
    Green,
    Blue,
}

impl HistogramInk {
    /// Its colour, faint, in the theme `t`, through `fade` as the curve is enabled.
    pub(super) fn colour(self, t: &theme::Theme, fade: impl Fn(Color32) -> Color32) -> Color32 {
        let channel = |colour: Color32| fade(colour).gamma_multiply(CHANNEL_OPACITY);
        match self {
            HistogramInk::Grey => fade(t.colors.text_secondary).gamma_multiply(HISTOGRAM_OPACITY),
            HistogramInk::Red => channel(super::histogram::RED),
            HistogramInk::Green => channel(super::histogram::GREEN),
            HistogramInk::Blue => channel(super::histogram::BLUE),
        }
    }
}

/// How an axis places its values, 0 to 1, along the plot. For display only: the points and
/// the actions stay in the caller's values.
#[derive(Clone, Copy, Debug, Default)]
pub enum Axis {
    #[default]
    Linear,
    /// darktable's logarithmic graph scale, `ln(1 + b·v) / ln(1 + b)`: the larger `b`, the
    /// more room the shadows get. `b` of 0 or less is linear.
    Log(f32),
    /// Any increasing mapping of 0..1 onto 0..1, with its inverse.
    Custom {
        to_plot: fn(f32) -> f32,
        from_plot: fn(f32) -> f32,
    },
}

impl Axis {
    /// Where the value `v` sits along the axis, from 0 to 1.
    fn place(self, v: f32) -> f32 {
        match self {
            Axis::Log(b) if b > 0.0 => (b * v).ln_1p() / b.ln_1p(),
            Axis::Custom { to_plot, .. } => to_plot(v),
            _ => v,
        }
    }

    /// The value at `f` along the axis, the inverse of [`Axis::place`].
    fn value(self, f: f32) -> f32 {
        match self {
            Axis::Log(b) if b > 0.0 => (b.ln_1p() * f).exp_m1() / b,
            Axis::Custom { from_plot, .. } => from_plot(f),
            _ => f,
        }
    }

    /// `v` moved `delta` along the axis, within it.
    fn nudge(self, v: f32, delta: f32) -> f32 {
        if delta == 0.0 {
            v
        } else {
            self.value((self.place(v) + delta).clamp(0.0, 1.0))
        }
    }
}

/// What the user did to the curve this frame. Points are counted from 0, in increasing x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurveAction {
    /// Point `index` moves to (`x`, `y`); `done` on the last change of a drag and on a key.
    Move {
        index: usize,
        x: f32,
        y: f32,
        done: bool,
    },
    /// A new point at (`x`, `y`), to go among the others by its x.
    Add { x: f32, y: f32 },
    /// Point `index` goes; never the first or the last, unless the handles are the ends.
    Remove(usize),
    /// The black point handle moves; `done` as for `Move`.
    BlackPoint { value: f32, done: bool },
    /// The white point handle moves; `done` as for `Move`.
    WhitePoint { value: f32, done: bool },
    /// The curve back to its default, which the caller knows.
    Reset,
}

/// The curve to draw through the points.
#[derive(Clone, Copy)]
enum Samples<'a> {
    /// Straight lines between the points.
    Lines,
    /// Outputs at evenly spaced inputs from 0 to 1.
    Even(&'a [f32]),
    Function(&'a dyn Fn(f32) -> f32),
}

/// The black and white point handles, and whether they are the curve's own ends.
#[derive(Clone, Copy)]
struct Handles {
    black: f32,
    white: f32,
    ends: bool,
}

pub struct Curve<'a> {
    name: &'a str,
    points: &'a [(f32, f32)],
    samples: Samples<'a>,
    handles: Option<Handles>,
    x_axis: Axis,
    y_axis: Axis,
    histograms: Vec<(HistogramInk, &'a [f32])>,
    /// The histograms' scale and the count that reaches the plot's top.
    histogram_scale: Scale,
    histogram_peak: f32,
    max_points: usize,
    step: f32,
    corners: bool,
    enabled: bool,
    reading: Option<[f32; 3]>,
    choose: Option<f32>,
}

impl<'a> Curve<'a> {
    /// `name` is the curve's full, translated name, unique in its tool ("Curves,
    /// Red"): what screen readers say, and the curve's id. `points` are (x, y) from 0 to 1,
    /// in increasing x.
    pub fn new(name: &'a str, points: &'a [(f32, f32)]) -> Self {
        Curve {
            name,
            points,
            samples: Samples::Lines,
            handles: None,
            x_axis: Axis::Linear,
            y_axis: Axis::Linear,
            histograms: Vec::new(),
            histogram_scale: Scale::Linear,
            histogram_peak: 0.0,
            max_points: usize::MAX,
            step: STEP,
            corners: false,
            enabled: true,
            reading: None,
            choose: None,
        }
    }

    /// The curve as outputs at evenly spaced inputs from 0 to 1, at least two.
    pub fn samples(mut self, outputs: &'a [f32]) -> Self {
        if outputs.len() >= 2 {
            self.samples = Samples::Even(outputs);
        }
        self
    }

    /// The curve as a function of the input, sampled once per point of the plot's width.
    pub fn function(mut self, curve: &'a dyn Fn(f32) -> f32) -> Self {
        self.samples = Samples::Function(curve);
        self
    }

    /// Black and white point handles under the plot, at these inputs, as levels: they move
    /// on their own, at least 0.05 apart, and the curve's first and last points stay.
    pub fn levels(mut self, black: f32, white: f32) -> Self {
        self.handles = Some(Handles {
            black,
            white,
            ends: false,
        });
        self
    }

    /// Black and white point handles that are the curve's own ends, (`black`, 0) and
    /// (`white`, 1). The points are those between them, every one can go, and points and
    /// handles keep to their order. The curve drawn should run from end to end.
    pub fn ends(mut self, black: f32, white: f32) -> Self {
        self.handles = Some(Handles {
            black,
            white,
            ends: true,
        });
        self
    }

    /// The same scale on both axes.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.x_axis = axis;
        self.y_axis = axis;
        self
    }

    pub fn axes(mut self, x: Axis, y: Axis) -> Self {
        self.x_axis = x;
        self.y_axis = y;
        self
    }

    /// A faint histogram behind the curve, in grey: bins evenly spaced over the inputs, at
    /// any scale, linear; the tallest fills the plot.
    pub fn histogram(self, bins: &'a [f32]) -> Self {
        let tallest = bins.iter().copied().fold(0.0, f32::max);
        self.histograms(&[(HistogramInk::Grey, bins)], Scale::Linear, tallest)
    }

    /// Faint histograms behind the curve, each in its colour, drawn in order, the later
    /// over the earlier: bins evenly spaced over the inputs, all on `scale`, the Scopes'
    /// histogram's linear or logarithmic one, with a bin of `peak` reaching the plot's top
    /// and a taller one cut there ([`Scale::share`]). None drawn for a `peak` of 0.
    pub fn histograms(
        mut self,
        histograms: &[(HistogramInk, &'a [f32])],
        scale: Scale,
        peak: f32,
    ) -> Self {
        self.histograms = histograms.to_vec();
        self.histogram_scale = scale;
        self.histogram_peak = peak;
        self
    }

    /// The most points the curve takes: adding stops there.
    pub fn max_points(mut self, max: usize) -> Self {
        self.max_points = max;
        self
    }

    /// How far one press of an arrow key moves a point or a handle, as a share of the plot:
    /// a hundredth unless set.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// The first and last points are the curve's ends, at its corners by default: a
    /// double-click or Delete on one puts it back at its corner, (0, 0) or (1, 1), as a
    /// move, where it never goes, as darktable's right-click on an end node of its rgb
    /// curve does.
    pub fn corners(mut self) -> Self {
        self.corners = true;
        self
    }

    /// A reading of the inputs, from `low` to `high` with `mean` its average, marked on the
    /// plot behind the curve: the range shaded in the accent, a dashed accent line at the
    /// average. A reading of one input, `low` and `high` at `mean`, draws the line alone.
    pub fn reading(mut self, low: f32, mean: f32, high: f32) -> Self {
        self.reading = Some([low, mean, high]);
        self
    }

    /// The point at the input `x` chosen, as a pick chooses the point it added or found,
    /// shown chosen while `x` is given, and for the keys once the plot has focus, by a
    /// click or Tab: once the curve has a point
    /// there, and once for each pick given in turn, its `x` with the [`Curve::reading`] it
    /// comes with, so the keys may choose another while it is still given. It takes no focus, which stays where it is: on the photo, for a
    /// picker on it, whose arrows move its area there (decision 79).
    pub fn choose(mut self, x: f32) -> Self {
        self.choose = Some(x);
        self
    }

    /// A disabled curve is dimmed and ignores input.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Option<CurveAction> {
        self.show_at(ui).0
    }

    /// [`Curve::show`], with the point at hand, whose input and output a readout shows: the
    /// point dragged or under the pointer, else the chosen one while the plot has focus or
    /// a pick's choice holds ([`Curve::choose`]); none with neither.
    pub fn show_at(self, ui: &mut Ui) -> (Option<CurveAction>, Option<(f32, f32)>) {
        // A value that is not a number would draw nowhere and break the limits: read it as
        // the axis's start, or a white point as its end.
        let finite = |v: f32, or: f32| if v.is_finite() { v } else { or };
        let points: Vec<(f32, f32)> = self
            .points
            .iter()
            .map(|&(x, y)| (finite(x, 0.0), finite(y, 0.0)))
            .collect();
        let handles = self.handles.map(|h| Handles {
            black: finite(h.black, 0.0),
            white: finite(h.white, 1.0),
            ..h
        });
        Curve {
            points: &points,
            handles,
            ..self
        }
        .draw(ui)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one widget's drawing and its input, in the order egui needs them"
    )]
    fn draw(self, ui: &mut Ui) -> (Option<CurveAction>, Option<(f32, f32)>) {
        let t = theme(ui.ctx());
        let tr = translator(ui.ctx());
        let id = ui.make_persistent_id(("curve", self.name));
        let side = ui.available_width();
        let shape = marker(ui.ctx());
        let handle_height = shape.size(&t.sizes).y;
        let strip_height = if self.handles.is_some() {
            HANDLE_ABOVE + handle_height + HANDLE_BELOW
        } else {
            0.0
        };
        let (outer, _) = ui.allocate_exact_size(vec2(side, side + strip_height), Sense::hover());
        let frame = Rect::from_min_size(outer.min, vec2(side, side));
        // The border runs inside `ground`, a hairline wide; the plot is its line's middle, so
        // the points at the ends sit centred on it.
        let ground = frame.shrink(t.spacing.s);
        let plot = Plot {
            area: ground.shrink(t.shape.hairline / 2.0),
            x: self.x_axis,
            y: self.y_axis,
        };
        let fade = |c: Color32| {
            if self.enabled {
                c
            } else {
                c.gamma_multiply(DISABLED)
            }
        };
        let n = self.points.len();
        let mut state: State = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        state.selected = state.selected.filter(|_| n > 0).map(|s| s.min(n - 1));
        let mut actions: Vec<CurveAction> = Vec::new();

        let sense = if self.enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let response = ui.interact(frame, id, sense);
        touch::disabled(&response, !self.enabled);
        let down = response.is_pointer_button_down_on();
        let pressed = down && ui.input(|i| i.pointer.primary_pressed());
        let origin = ui.input(|i| i.pointer.press_origin());

        // A point asked for lately: choose it once the caller has it, and drag it while the
        // pointer that added it is still down.
        if let Some((x, frames)) = state.added.take() {
            match self
                .points
                .iter()
                .position(|p| (p.0 - x).abs() <= ADDED_WITHIN)
            {
                Some(i) => {
                    state.selected = Some(i);
                    if down && !pressed && state.drag.is_none() {
                        let at = plot.at(self.points[i]);
                        state.drag = Some(Drag {
                            index: i,
                            offset: origin.map_or(Vec2::ZERO, |o| at - o),
                        });
                    }
                }
                None if frames > 1 => state.added = Some((x, frames - 1)),
                None => {}
            }
        }

        // The point a pick chose, once the caller has it. The focus stays where it is, on
        // the photo for a picker on it, so the arrows go on moving its area there.
        let pick = self.choose.map(|x| (x, self.reading));
        match pick {
            Some((x, _)) if state.chosen != pick => {
                if let Some(i) = self
                    .points
                    .iter()
                    .position(|p| (p.0 - x).abs() <= ADDED_WITHIN)
                {
                    state.selected = Some(i);
                    state.chosen = pick;
                }
            }
            Some(_) => {}
            None => state.chosen = None,
        }

        // Pressing takes the point under the pointer, or adds one.
        if self.enabled
            && pressed
            && let Some(origin) = origin
        {
            if !response.has_focus() {
                response.request_focus();
            }
            state.drag = None;
            if let Some(i) = self.point_near(&plot, origin) {
                state.selected = Some(i);
                state.drag = Some(Drag {
                    index: i,
                    offset: plot.at(self.points[i]) - origin,
                });
            } else if let Some((x, y)) = self.new_point(&plot, origin) {
                actions.push(CurveAction::Add { x, y });
                state.added = Some((x, ADDED_FRAMES));
            }
        }

        // A double-click or a right-click removes the point under the pointer, found from
        // the click alone: a press and its release in one frame, as a quick tap makes, never
        // starts a drag.
        let removing = self.enabled && (response.double_clicked() || response.secondary_clicked());
        if removing
            && let Some(i) =
                (response.interact_pointer_pos()).and_then(|p| self.point_near(&plot, p))
        {
            state.selected = Some(i);
            state.drag = None;
            actions.extend(self.removed(i));
        }

        // Dragging, and what the release does: a point let go on an end, or past it, goes.
        if let Some(drag) = state
            .drag
            .filter(|d| self.enabled && d.index < n && !removing)
        {
            let index = drag.index;
            let pointer = (response.interact_pointer_pos()).map(|p| plot.values(p + drag.offset));
            let to = pointer.map(|v| self.clamped(index, v));
            if response.drag_stopped()
                && pointer.is_some_and(|(x, _)| self.on_an_end(&plot, index, x))
            {
                actions.push(CurveAction::Remove(index));
            } else if response.dragged() || response.drag_stopped() {
                let done = response.drag_stopped();
                let (x, y) = to.unwrap_or(self.points[index]);
                if (x, y) != self.points[index] || done {
                    actions.push(CurveAction::Move { index, x, y, done });
                }
            }
            if !down {
                state.drag = None;
            }
        } else {
            state.drag = None;
        }

        // Keys: only those the app leaves a focused control, none with Ctrl but the arrows'
        // tenth of a step (`docs/gui.md`, Keyboard and actions). Moving repeats while a key
        // is held; adding, removing and resetting happen once a press.
        if self.enabled && response.has_focus() {
            keep_keys(
                ui.ctx(),
                id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
            let current = state.selected.or((n > 0).then_some(0));
            let os = ui.ctx().os();
            // Each press in order, with its own modifiers: a move is held to the plot and
            // the neighbours before the next, and a key that chooses a point chooses it for
            // the moves after it. The curve reports one action a frame, so a point chosen
            // after another moved takes the moves after it alone. Keys with Ctrl but the
            // arrows' tenth, and Alt's elsewhere, are the app's.
            let mut selected = current;
            let mut at = current.map(|c| self.points[c]);
            let keys = [
                Key::ArrowRight,
                Key::ArrowLeft,
                Key::ArrowUp,
                Key::ArrowDown,
                Key::Home,
                Key::End,
                Key::PageUp,
                Key::PageDown,
            ];
            ui.input_mut(|i| {
                take_presses(i, &keys, |key, modifiers| {
                    let direction = match key {
                        Key::ArrowRight => vec2(1.0, 0.0),
                        Key::ArrowLeft => vec2(-1.0, 0.0),
                        Key::ArrowUp => vec2(0.0, 1.0),
                        Key::ArrowDown => vec2(0.0, -1.0),
                        _ => Vec2::ZERO,
                    };
                    if direction != Vec2::ZERO {
                        let Some(scale) = key_scale(os, modifiers) else {
                            return false;
                        };
                        if let (Some(index), Some((x, y))) = (selected, at) {
                            // Only the axis the key moves along changes, whatever its scale.
                            let nudge = direction * scale as f32 * self.step;
                            at = Some(self.clamped(
                                index,
                                (plot.x.nudge(x, nudge.x), plot.y.nudge(y, nudge.y)),
                            ));
                        }
                    } else if modifiers.command || modifiers.ctrl {
                        return false;
                    } else if let Some(c) = selected {
                        let index = match key {
                            Key::Home => 0,
                            Key::End => n - 1,
                            Key::PageUp => c.saturating_sub(1),
                            _ => (c + 1).min(n - 1),
                        };
                        // The point kept keeps its moves; another starts from where it is.
                        if selected != Some(index) {
                            selected = Some(index);
                            at = Some(self.points[index]);
                        }
                    }
                    true
                });
            });
            // Adding, removing and resetting happen once a press.
            let (add, remove, reset) = ui.input(|i| {
                let command = i.modifiers.command || i.modifiers.ctrl;
                let add = !command && (pressed_once(i, Key::Insert) || pressed_once(i, Key::Plus));
                let delete =
                    !command && (pressed_once(i, Key::Delete) || pressed_once(i, Key::Backspace));
                (
                    add,
                    delete && !i.modifiers.shift,
                    delete && i.modifiers.shift,
                )
            });
            state.selected = selected;
            if let (Some(index), Some((x, y))) = (selected, at)
                && (x, y) != self.points[index]
            {
                actions.push(CurveAction::Move {
                    index,
                    x,
                    y,
                    done: true,
                });
            }
            if add && let Some((x, y)) = self.midway(&plot, state.selected) {
                actions.push(CurveAction::Add { x, y });
                state.added = Some((x, ADDED_FRAMES));
            }
            if reset {
                state.drag = None;
                state.added = None;
                actions.push(CurveAction::Reset);
            } else if remove && let Some(action) = state.selected.and_then(|i| self.removed(i)) {
                state.drag = None;
                state.added = None;
                actions.push(action);
            }
        }

        // What screen readers hear: the plot as a list of points, the chosen one active.
        // Each point's coordinates are in its name, which is what VoiceOver reads of a list
        // item.
        let help = tr.text(if ui.ctx().os() == OperatingSystem::Mac {
            "curve-keys-mac"
        } else {
            "curve-keys"
        });
        response.widget_info(|| WidgetInfo::labeled(Role::ListBox, self.enabled, self.name));
        let active = state.selected.map(|s| point_id(id, s).accesskit_id());
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_description(help);
            if let Some(active) = active {
                node.set_active_descendant(active);
            }
        });
        let points_ui = ui.new_child(UiBuilder::new().max_rect(frame).accessibility_parent(id));
        for (i, &(x, y)) in self.points.iter().enumerate() {
            let label = point_text(&tr, i, x, y);
            let point = points_ui.interact(
                Rect::from_center_size(plot.at((x, y)), Vec2::splat(2.0 * HIT)),
                point_id(id, i),
                Sense::hover(),
            );
            point.widget_info(|| WidgetInfo::labeled(Role::ListBoxOption, self.enabled, &label));
            let chosen = state.selected == Some(i);
            ui.ctx()
                .accesskit_node_builder(point.id, |node| node.set_selected(chosen));
        }

        // The handles, each a slider of its own.
        let strip = Rect::from_min_size(frame.left_bottom(), vec2(side, strip_height));
        let mut handles = Vec::new();
        if let Some(Handles { black, white, ends }) = self.handles {
            let mut args = Args::new();
            args.set("control", self.name);
            // Levels keep apart from each other; ends keep to the points' order too.
            let (black_high, white_low) = if ends {
                (
                    below(self.points.first().map_or(white, |p| p.0), MIN_GAP),
                    above(self.points.last().map_or(black, |p| p.0), MIN_GAP),
                )
            } else {
                (below(white, LEVELS_GAP), above(black, LEVELS_GAP))
            };
            for (level, message, is_black) in [
                (
                    Level {
                        id: id.with("black"),
                        value: black,
                        low: 0.0,
                        high: black_high,
                        default: 0.0,
                        step: self.step,
                    },
                    "curve-black-point",
                    true,
                ),
                (
                    Level {
                        id: id.with("white"),
                        value: white,
                        low: white_low,
                        high: 1.0,
                        default: 1.0,
                        step: self.step,
                    },
                    "curve-white-point",
                    false,
                ),
            ] {
                let name = tr.text_with(message, Some(&args));
                let (handle, set) =
                    level_handle(ui, &plot, strip, level, self.enabled, &mut state.grab);
                // In percent, to a hundredth, as a screen reader should say it: 4, not
                // 3.9999998.
                let heard = |v: f32| (f64::from(v) * 10_000.0).round() / 100.0;
                let (value, low, high, step) = (
                    heard(level.value),
                    heard(level.low),
                    heard(level.settle(level.high)),
                    heard(level.step),
                );
                handle.widget_info(|| WidgetInfo::slider(self.enabled, value, &name));
                ui.ctx().accesskit_node_builder(handle.id, |node| {
                    node.set_min_numeric_value(low);
                    node.set_max_numeric_value(high);
                    node.set_numeric_value_step(step);
                    node.add_action(Action::SetValue);
                    node.add_action(Action::Increment);
                    node.add_action(Action::Decrement);
                });
                if let Some((value, done)) = set {
                    actions.push(if is_black {
                        CurveAction::BlackPoint { value, done }
                    } else {
                        CurveAction::WhitePoint { value, done }
                    });
                }
                handles.push((level.value, handle));
            }
        }

        // The point at hand: dragged or under the pointer, else the chosen one while
        // focused or while a pick's choice holds, the focus left on the photo.
        let pointer = under_pointer(ui, frame, Some(id))
            .then(|| ui.input(|i| i.pointer.hover_pos()))
            .flatten()
            .filter(|_| self.enabled);
        let hovered = pointer.and_then(|p| self.point_near(&plot, p));
        let dragged = state.drag.map(|d| d.index).filter(|&i| i < n);
        let focused = response.has_focus();
        let picked = pick.is_some() && state.chosen == pick;
        let at_hand = dragged
            .or(hovered)
            .or(state.selected.filter(|_| focused || picked))
            .and_then(|i| self.points.get(i).copied());

        // Drawing.
        if ui.is_rect_visible(outer) {
            let painter = ui.painter();
            // The border is the plot's edge, as the Tone Equalizer's; the space left round
            // it keeps the points at the ends whole.
            painter.rect(
                ground,
                0.0,
                t.colors.sunken,
                Stroke::new(t.shape.hairline, t.colors.divider),
                StrokeKind::Inside,
            );
            let inside = painter.with_clip_rect(frame.intersect(painter.clip_rect()));
            let (scale, peak) = (self.histogram_scale, self.histogram_peak);
            for mesh in histograms(&plot, &self.histograms, scale, peak, &t, fade) {
                inside.add(mesh);
            }
            let grid = Stroke::new(t.shape.hairline, t.colors.divider);
            for k in 1..4 {
                let f = k as f32 / 4.0;
                let x = plot.area.left() + f * plot.area.width();
                let y = plot.area.bottom() - f * plot.area.height();
                inside.vline(x, plot.area.y_range(), grid);
                inside.hline(plot.area.x_range(), y, grid);
            }
            if let Some([low, mean, high]) = self.reading {
                let accent = fade(t.colors.accent);
                let [low, high] = [low.min(high), high.max(low)].map(|v| plot.x_at(v));
                if high > low {
                    let band = Rect::from_x_y_ranges(low..=high, plot.area.y_range());
                    inside.rect_filled(band, 0.0, accent.gamma_multiply(READING_OPACITY));
                }
                let x = plot.x_at(mean);
                inside.extend(Shape::dashed_line(
                    &[pos2(x, plot.area.top()), pos2(x, plot.area.bottom())],
                    Stroke::new(t.shape.hairline, accent),
                    4.0,
                    4.0,
                ));
            }
            let identity: Vec<Pos2> = (0..=64)
                .map(|k| {
                    let v = k as f32 / 64.0;
                    plot.at((v, v))
                })
                .collect();
            inside.extend(Shape::dashed_line(
                &identity,
                Stroke::new(t.shape.hairline, fade(t.colors.border)),
                4.0,
                4.0,
            ));
            let columns = plot.area.width().ceil().max(2.0) as usize;
            let line: Vec<Pos2> = (0..=columns)
                .map(|k| {
                    let x = plot.x.value(k as f32 / columns as f32);
                    plot.at((x, self.height_at(x)))
                })
                .collect();
            inside.line(line, Stroke::new(t.sizes.curve_line, fade(t.colors.text)));

            for (i, &point) in self.points.iter().enumerate() {
                CurvePoint {
                    hovered: hovered == Some(i),
                    dragged: dragged == Some(i),
                    chosen: (focused || picked || dragged.is_some()) && state.selected == Some(i),
                    lit: (focused || picked || dragged.is_some()) && state.selected == Some(i),
                    focused,
                }
                .paint(painter, plot.at(point), &t, fade);
            }
            // With no point to choose, as a curve whose handles are its ends starts, the
            // plot itself shows the focus.
            if focused && state.selected.is_none() {
                focus_ring(painter, ground, &t);
            }

            // The handles mark their inputs with the slider row's marker. The plot sits
            // inside its frame, so they stay whole at its ends.
            for (value, handle) in &handles {
                let centre = pos2(
                    plot.x_at(*value),
                    strip.top() + HANDLE_ABOVE + handle_height / 2.0,
                );
                shape.paint(painter, centre, handle, &t, fade);
                if handle.has_focus() {
                    focus_ring(painter, handle.rect.shrink2(vec2(1.0, 0.0)), &t);
                }
            }
        }

        if !actions.is_empty() || state.added.is_some() {
            // The caller applies what the curve reported; draw it on the next frame.
            ui.ctx().request_repaint();
        }
        ui.data_mut(|d| d.insert_temp(id, state));

        // One action a frame: resetting wins, then removing, adding and moving.
        actions.sort_by_key(|a| match a {
            CurveAction::Reset => 0,
            CurveAction::Remove(_) => 1,
            CurveAction::Add { .. } => 2,
            CurveAction::Move { .. } => 3,
            CurveAction::BlackPoint { .. } | CurveAction::WhitePoint { .. } => 4,
        });
        (actions.into_iter().next(), at_hand)
    }

    /// The curve's output at the input `x`, within 0 to 1.
    fn height_at(&self, x: f32) -> f32 {
        let y = match self.samples {
            Samples::Function(curve) => curve(x),
            Samples::Even(outputs) => {
                let at = x.clamp(0.0, 1.0) * (outputs.len() - 1) as f32;
                let i = (at as usize).min(outputs.len() - 2);
                outputs[i] + (outputs[i + 1] - outputs[i]) * (at - i as f32)
            }
            Samples::Lines => joined(self.points, x),
        };
        if y.is_finite() {
            y.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The point within reach of `p`, the nearest if several are.
    fn point_near(&self, plot: &Plot, p: Pos2) -> Option<usize> {
        self.points
            .iter()
            .enumerate()
            .map(|(i, &point)| (i, plot.at(point).distance(p)))
            .filter(|&(_, distance)| distance <= HIT)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The handles, when they are the curve's own ends.
    fn end_handles(&self) -> Option<(f32, f32)> {
        self.handles.filter(|h| h.ends).map(|h| (h.black, h.white))
    }

    /// Whether point `index` may go: any but the first and the last, or any at all when the
    /// handles are the curve's ends.
    fn removable(&self, index: usize) -> bool {
        let n = self.points.len();
        index < n && (self.end_handles().is_some() || (index > 0 && index + 1 < n))
    }

    /// Whether point `index`, let go at `x` before its neighbours hold it back, is on an end
    /// or past it, within [`END_NEAR`] of the plot's width, so that it goes: only a point
    /// that may go, so never the first or the last. The ends are the handles when they are
    /// the curve's, else the first and the last point.
    fn on_an_end(&self, plot: &Plot, index: usize, x: f32) -> bool {
        let Some(last) = self.points.last() else {
            return false;
        };
        if !self.removable(index) {
            return false;
        }
        let (first, last) = self.end_handles().unwrap_or((self.points[0].0, last.0));
        let at = plot.x.place(x);
        at <= plot.x.place(first) + END_NEAR || at >= plot.x.place(last) - END_NEAR
    }

    /// What a double-click, a right-click or Delete on point `index` does: removes it where it may go;
    /// with [`Self::corners`], puts the first or last back at its corner, where it is not
    /// there yet; else nothing.
    fn removed(&self, index: usize) -> Option<CurveAction> {
        if self.removable(index) {
            return Some(CurveAction::Remove(index));
        }
        let last = self.points.len().checked_sub(1)?;
        let corner = match index {
            0 => 0.0,
            i if i == last => 1.0,
            _ => return None,
        };
        (self.corners && self.points[index] != (corner, corner)).then_some(CurveAction::Move {
            index,
            x: corner,
            y: corner,
            done: true,
        })
    }

    /// Where the points may lie in x: the plot, or between the handles when they are the
    /// curve's ends.
    fn span(&self) -> (f32, f32) {
        self.end_handles().map_or((0.0, 1.0), |(black, white)| {
            (above(black, MIN_GAP), below(white, MIN_GAP))
        })
    }

    /// The point a press at `p` adds: on the curve if the press is near it, else where the
    /// press is. None when the curve is full, another point is closer than the gap, or it
    /// is outside the ends.
    fn new_point(&self, plot: &Plot, p: Pos2) -> Option<(f32, f32)> {
        if self.points.len() >= self.max_points {
            return None;
        }
        let (x, y) = plot.values(p);
        let (start, end) = self.span();
        if x < start || x > end || !self.points.iter().all(|q| apart(q.0, x)) {
            return None;
        }
        let on_curve = self.height_at(x);
        let near = (plot.at((x, on_curve)).y - p.y).abs() <= HIT;
        Some((x, if near { on_curve } else { y }))
    }

    /// A point midway, along the plot, between the chosen point and the next one (the one
    /// before it for the last), on the curve. When the handles are the ends they count as
    /// neighbours, so a curve with no points takes one midway between them.
    fn midway(&self, plot: &Plot, chosen: Option<usize>) -> Option<(f32, f32)> {
        if self.points.len() >= self.max_points {
            return None;
        }
        let ends = self.end_handles();
        let xs: Vec<f32> = ends
            .map(|e| e.0)
            .into_iter()
            .chain(self.points.iter().map(|p| p.0))
            .chain(ends.map(|e| e.1))
            .collect();
        let at = chosen.map_or(0, |i| i + usize::from(ends.is_some()));
        if xs.len() < 2 || at >= xs.len() {
            return None;
        }
        let (a, b) = if at + 1 < xs.len() {
            (xs[at], xs[at + 1])
        } else {
            (xs[at - 1], xs[at])
        };
        let x = plot.x.value((plot.x.place(a) + plot.x.place(b)) / 2.0);
        (apart(a, x) && apart(x, b)).then(|| (x, self.height_at(x)))
    }

    /// (`x`, `y`) kept within the plot and, in x, at least the gap from point `index`'s
    /// neighbours.
    fn clamped(&self, index: usize, (x, y): (f32, f32)) -> (f32, f32) {
        let (start, end) = self.span();
        let low = index
            .checked_sub(1)
            .map_or(start, |before| above(self.points[before].0, MIN_GAP));
        let high = self
            .points
            .get(index + 1)
            .map_or(end, |after| below(after.0, MIN_GAP));
        (within(x, low, high), within(y, 0.0, 1.0))
    }
}

/// The plot's square inside its frame, and how values map onto it.
struct Plot {
    area: Rect,
    x: Axis,
    y: Axis,
}

impl Plot {
    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        pos2(
            self.x_at(x),
            self.area.bottom() - self.y.place(y) * self.area.height(),
        )
    }

    fn x_at(&self, x: f32) -> f32 {
        self.area.left() + self.x.place(x) * self.area.width()
    }

    /// The values at `p`, within the plot.
    fn values(&self, p: Pos2) -> (f32, f32) {
        let fx = ((p.x - self.area.left()) / self.area.width()).clamp(0.0, 1.0);
        let fy = ((self.area.bottom() - p.y) / self.area.height()).clamp(0.0, 1.0);
        (self.x.value(fx), self.y.value(fy))
    }
}

/// The value just far enough above `x` to be `gap` from it in f32, where `x + gap` can fall
/// a hair short.
fn above(x: f32, gap: f32) -> f32 {
    let mut v = x + gap;
    while v - x < gap {
        v = v.next_up();
    }
    v
}

/// The value just far enough below `x` to be `gap` from it in f32.
fn below(x: f32, gap: f32) -> f32 {
    let mut v = x - gap;
    while x - v < gap {
        v = v.next_down();
    }
    v
}

/// Whether two points' x are at least the gap apart, measured as the caller measures it.
fn apart(a: f32, b: f32) -> bool {
    (b - a).abs() >= MIN_GAP
}

/// `v` within `low` and `high`, never panicking: a `high` below `low` gives `low`.
fn within(v: f32, low: f32, high: f32) -> f32 {
    v.max(low).min(high.max(low))
}

/// Whether `key` went down this frame, not counting a held key's repeats.
pub(super) fn pressed_once(i: &InputState, key: Key) -> bool {
    i.events.iter().any(|event| {
        matches!(
            event,
            Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key
        )
    })
}

/// What the curve keeps between frames, in egui's memory. Never a value the caller owns.
#[derive(Clone, Copy, Debug, Default)]
struct State {
    /// The point the keys act on.
    selected: Option<usize>,
    drag: Option<Drag>,
    /// The x of a point just asked for, and for how many more frames to look for it: it is
    /// chosen once the caller has it.
    added: Option<(f32, u8)>,
    /// The input [`Curve::choose`] last chose a point at, with the reading it came with,
    /// so each pick chooses once.
    chosen: Option<(f32, Option<[f32; 3]>)>,
    /// How far a dragged handle sits from the pointer, in x.
    grab: f32,
}

/// A point being dragged, and where it sits from the pointer, so it never jumps to it.
#[derive(Clone, Copy, Debug)]
struct Drag {
    index: usize,
    offset: Vec2,
}

/// A handle's value, limits and key step.
#[derive(Clone, Copy)]
struct Level {
    id: Id,
    value: f32,
    low: f32,
    high: f32,
    /// Where a double-click or Delete puts it: its end of the axis.
    default: f32,
    step: f32,
}

impl Level {
    fn settle(self, v: f32) -> f32 {
        within(v, self.low, self.high)
    }
}

/// One of the level handles under the plot: its response, and a new value with whether it
/// is done.
fn level_handle(
    ui: &Ui,
    plot: &Plot,
    strip: Rect,
    level: Level,
    enabled: bool,
    grab: &mut f32,
) -> (Response, Option<(f32, bool)>) {
    let x = plot.x_at(level.value);
    let rect = Rect::from_x_y_ranges(x - HIT..=x + HIT, strip.y_range());
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, level.id, sense);
    touch::disabled(&response, !enabled);
    if !enabled {
        return (response, None);
    }
    let place = plot.x.place(level.value);
    let along = |f: f32| level.settle(plot.x.value(f.clamp(0.0, 1.0)));
    let mut set = None;
    if response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
        if !response.has_focus() {
            response.request_focus();
        }
        if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
            *grab = x - origin.x;
        }
    }
    if response.double_clicked() {
        set = Some((level.settle(level.default), true));
    } else if (response.dragged() || response.drag_stopped())
        && let Some(p) = response.interact_pointer_pos()
    {
        let value = along((p.x + *grab - plot.area.left()) / plot.area.width());
        let done = response.drag_stopped();
        if value != level.value || done {
            set = Some((value, done));
        }
    }
    if response.has_focus() {
        keep_keys(
            ui.ctx(),
            level.id,
            EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
        let os = ui.ctx().os();
        // Each press in order, with its own modifiers, held in the range before the next. A
        // modifier of the app's leaves the steps to it, and so does Ctrl with Page Up and
        // Page Down and with the other keys: only the arrows take its tenth.
        let mut keyed = None;
        let keys = [
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowLeft,
            Key::ArrowDown,
            Key::PageUp,
            Key::PageDown,
            Key::Home,
            Key::End,
            Key::Delete,
            Key::Backspace,
        ];
        ui.input_mut(|i| {
            take_presses(i, &keys, |key, modifiers| {
                let command = modifiers.command || modifiers.ctrl;
                let page = matches!(key, Key::PageUp | Key::PageDown);
                let steps = match key {
                    Key::ArrowRight | Key::ArrowUp => 1.0,
                    Key::ArrowLeft | Key::ArrowDown => -1.0,
                    Key::PageUp => PAGE,
                    Key::PageDown => -PAGE,
                    _ => 0.0,
                };
                if steps != 0.0 {
                    let Some(scale) = key_scale(os, modifiers).filter(|_| !(page && command))
                    else {
                        return false;
                    };
                    let at = plot.x.place(keyed.unwrap_or(level.value));
                    keyed = Some(along(at + steps * scale as f32 * level.step));
                } else if command {
                    return false;
                } else {
                    keyed = Some(match key {
                        Key::Home => level.settle(level.low),
                        Key::End => level.settle(level.high),
                        _ => level.settle(level.default),
                    });
                }
                true
            });
        });
        if let Some(value) = keyed {
            set = Some((value, true));
        }
    }
    // A screen reader's steps, and a value in percent.
    let (more, less, typed) = ui.input(|i| {
        (
            i.num_accesskit_action_requests(level.id, Action::Increment),
            i.num_accesskit_action_requests(level.id, Action::Decrement),
            i.accesskit_action_requests(level.id, Action::SetValue)
                .filter_map(|request| match request.data {
                    Some(ActionData::NumericValue(v)) => Some(v),
                    _ => None,
                })
                .last(),
        )
    });
    if let Some(percent) = typed {
        set = Some((level.settle(percent as f32 / 100.0), true));
    } else if more != less {
        set = Some((
            along(place + (more as f32 - less as f32) * level.step),
            true,
        ));
    }
    (response, set)
}

fn point_id(curve: Id, index: usize) -> Id {
    curve.with(("point", index))
}

/// A value in percent, to a tenth, as the messages show it, a point's name and a readout
/// under the curve: 0.3 reads 30.0, never 30.000001.
pub fn percent(v: f32) -> f64 {
    (f64::from(v) * 1000.0).round() / 10.0
}

/// "Point 3: input 42%, output 51%": a point's name for screen readers, counted from 1.
fn point_text(tr: &Translator, index: usize, x: f32, y: f32) -> String {
    let mut args = Args::new();
    args.set("index", index + 1);
    args.set("input", percent(x));
    args.set("output", percent(y));
    tr.text_with("curve-point", Some(&args))
}

/// The points joined by straight lines, flat past the ends.
fn joined(points: &[(f32, f32)], x: f32) -> f32 {
    let after = points.partition_point(|p| p.0 <= x);
    match (
        after.checked_sub(1).map(|i| points[i]),
        points.get(after).copied(),
    ) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0).max(f32::EPSILON),
        (Some(only), None) | (None, Some(only)) => only.1,
        (None, None) => x,
    }
}

/// Each histogram's bins as bars from the plot's foot in its colour in `t`, through `fade`,
/// one mesh each in order, all on `scale` with a bin of `peak` reaching the top.
fn histograms(
    plot: &Plot,
    histograms: &[(HistogramInk, &[f32])],
    scale: Scale,
    peak: f32,
    t: &theme::Theme,
    fade: impl Fn(Color32) -> Color32 + Copy,
) -> Vec<Mesh> {
    if peak <= 0.0 {
        return Vec::new();
    }
    (histograms.iter())
        .map(|&(ink, bins)| histogram(plot, bins, scale, peak, ink.colour(t, fade)))
        .collect()
}

/// The histogram's bins as bars from the plot's foot, on `scale` with `peak` reaching its
/// top.
fn histogram(plot: &Plot, bins: &[f32], scale: Scale, peak: f32, colour: Color32) -> Mesh {
    let width = 1.0 / bins.len() as f32;
    bars(
        plot.area,
        |x| plot.x_at(x),
        bins,
        width,
        (scale, peak),
        colour,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_logarithmic_axis_inverts_and_keeps_its_ends() {
        let axis = Axis::Log(64.0);
        assert!(axis.place(0.0).abs() < 1e-6);
        assert!((axis.place(1.0) - 1.0).abs() < 1e-6);
        // The shadows get the room: a tenth of the input takes most of half the plot.
        assert!(axis.place(0.1) > 0.4);
        for v in [0.0, 0.01, 0.18, 0.5, 0.9, 1.0] {
            assert!((axis.value(axis.place(v)) - v).abs() < 1e-5, "{v}");
        }
        assert_eq!(Axis::Log(0.0).place(0.3), 0.3);
        // A nudge along one axis leaves the value alone when it is zero.
        assert_eq!(axis.nudge(0.37, 0.0), 0.37);
    }

    /// Several histograms are drawn in order, each in its colour, the channels' the scopes'
    /// own, on one scale: the peak given reaches the top, the others in proportion.
    #[test]
    fn several_histograms_share_one_scale_each_in_its_colour() {
        let t = theme::Theme::builtin(theme::Builtin::Dark);
        let plot = Plot {
            area: Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)),
            x: Axis::Linear,
            y: Axis::Linear,
        };
        let (grey, red, blue) = ([1.0, 2.0], [4.0, 0.0], [0.0, 3.0]);
        let drawn = histograms(
            &plot,
            &[
                (HistogramInk::Grey, &grey),
                (HistogramInk::Red, &red),
                (HistogramInk::Blue, &blue),
            ],
            Scale::Linear,
            4.0,
            &t,
            |c| c,
        );
        let colours: Vec<Color32> = drawn.iter().map(|mesh| mesh.vertices[0].color).collect();
        let channel = |c: Color32| c.gamma_multiply(CHANNEL_OPACITY);
        assert_eq!(
            colours,
            [
                t.colors.text_secondary.gamma_multiply(HISTOGRAM_OPACITY),
                channel(super::super::histogram::RED),
                channel(super::super::histogram::BLUE),
            ]
        );
        // Each bar's top, by the bin's height over the peak, red's 4.
        assert_eq!(tops(&drawn[0]), [75.0, 50.0]);
        assert_eq!(tops(&drawn[1]), [0.0]);
        assert_eq!(tops(&drawn[2]), [25.0]);
        // A peak past every bin leaves room over them; a bin past it is cut at the top.
        let one = |peak| {
            let drawn = histograms(
                &plot,
                &[(HistogramInk::Grey, &[1.0, 2.0])],
                Scale::Linear,
                peak,
                &t,
                |c| c,
            );
            tops(&drawn[0])
        };
        assert_eq!(one(8.0), [87.5, 75.0]);
        assert_eq!(one(1.0), [0.0, 0.0]);
        // No peak, nothing drawn.
        let none = [(HistogramInk::Grey, &[0.0; 4][..])];
        assert!(histograms(&plot, &none, Scale::Linear, 0.0, &t, |c| c).is_empty());
    }

    /// On the logarithmic scale each bar is as tall as the Scopes' histogram draws a bin of
    /// its count against the same peak: `ln(1 + count) / ln(1 + peak)` of the plot.
    #[test]
    fn a_logarithmic_histogram_is_as_tall_as_the_scopes() {
        let t = theme::Theme::builtin(theme::Builtin::Dark);
        let plot = Plot {
            area: Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)),
            x: Axis::Linear,
            y: Axis::Linear,
        };
        let peak = std::f32::consts::E * std::f32::consts::E - 1.0;
        let bins = [std::f32::consts::E - 1.0, peak, 0.0];
        let drawn = histograms(
            &plot,
            &[(HistogramInk::Grey, &bins)],
            Scale::Logarithmic,
            peak,
            &t,
            |c| c,
        );
        let expected: Vec<f32> = (bins.iter())
            .filter(|&&bin| bin > 0.0)
            .map(|&bin| 100.0 - Scale::Logarithmic.share(bin, peak) * 100.0)
            .collect();
        assert_eq!(tops(&drawn[0]), expected);
        // e − 1 against e² − 1: half the plot.
        assert!((tops(&drawn[0])[0] - 50.0).abs() < 1e-4);
    }

    /// Each bar's top in `mesh`, four vertices a bar.
    fn tops(mesh: &Mesh) -> Vec<f32> {
        let top =
            |rect: &[egui::epaint::Vertex]| rect.iter().map(|v| v.pos.y).fold(f32::MAX, f32::min);
        mesh.vertices.chunks(4).map(top).collect()
    }

    #[test]
    fn straight_lines_join_the_points_and_stay_flat_past_them() {
        let points = [(0.2, 0.1), (0.6, 0.9)];
        assert!((joined(&points, 0.4) - 0.5).abs() < 1e-6);
        assert_eq!(joined(&points, 0.0), 0.1);
        assert_eq!(joined(&points, 1.0), 0.9);
        assert_eq!(joined(&[], 0.3), 0.3);
    }

    #[test]
    fn the_gap_holds_in_f32_wherever_a_point_sits() {
        // `x + 0.0025` falls short of 0.0025 above `x` for most x in f32.
        for k in 0..1000 {
            let x = k as f32 / 1000.0;
            assert!(above(x, MIN_GAP) - x >= MIN_GAP, "{x}");
            assert!(x - below(x, MIN_GAP) >= MIN_GAP, "{x}");
            assert!(above(x, MIN_GAP) - x < MIN_GAP + 1e-6, "{x}");
        }
        assert!(above(f32::NAN, MIN_GAP).is_nan());
        assert_eq!(within(0.5, 0.6, 0.4), 0.6);
        assert_eq!(within(f32::NAN, 0.1, 0.9), 0.1);
    }
}
