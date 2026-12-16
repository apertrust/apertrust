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

//! The band graph: the editor under the tone equalizer's graph ([`Equalizer`]) and the
//! colour equalizer's ([`HueCurve`]), darktable's nodes at fixed places across, each one
//! value in a range (`docs/gui.md`, The band graph). It owns what the graphs share; what
//! each supplies is a [`Graph`].
//!
//! - **The model:** `n` nodes, each where its graph puts it across and at its value up the
//!   graph; through them the curve the caller samples, straight lines without it, or none
//!   ([`BandGraph::no_curve`]); a bar from the ground, the range's middle, to each node off
//!   it; the nodes as [`CurvePoint`]s, and where the graph wraps each drawn again a circle
//!   either side and everything clipped to the graph.
//! - **Choosing a node** ([`hit`]): the node nearest the pointer across, round the circle
//!   where the graph wraps, within the reach the graph gives across and up. The keys act on
//!   the chosen node, kept in egui's memory, with the focus ring round it, or round the
//!   graph while none is chosen.
//! - **Pointer:** a press focuses the graph and starts the graph's own drag, taking the node
//!   it is on where the graph's drag takes one; a double-click resets that node, or every
//!   node; a middle-click is reported, the graph changing nothing by it (the tool panel
//!   switches the tool's view, as darktable's does). The wheel steps the node nearest across
//!   as a slider row's wheel does ([`BandGraph::wheel`]), never during a drag.
//! - **Keys:** Page Up and Page Down choose the previous and the next node, Home and End the
//!   first and the last; the arrows move the chosen one by its step (Shift ten steps, Ctrl a
//!   tenth, Option on the Mac), up and right raising it, never by less than the last decimal
//!   shown, each press with the modifiers it came with and held within the range before the
//!   next, never during a drag; Delete resets it and Shift with Delete resets them all.
//!   Other keys with Ctrl, and the arrows with another of the app's modifiers, are left to
//!   the app.
//! - **Screen readers:** the graph is a group named by its full name and described as its
//!   graph says; each node is a slider named by its node, its value with its unit, its range
//!   and step, the chosen one active.
//!
//! [`Equalizer`]: super::Equalizer
//! [`HueCurve`]: super::HueCurve

use egui::accesskit::{Action, ActionData};
use egui::os::OperatingSystem;
use egui::{
    Color32, EventFilter, Id, Key, Painter, PointerButton, Pos2, Rect, Response, Role, Sense,
    Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2,
};

use super::curve::pressed_once;
use super::steps::take_presses;
use super::wheel::{Wheel, key_scale, notches};
use super::{CurvePoint, focus_ring, keep_keys, under_pointer};
use crate::Tip as _;
use crate::i18n::Args;
use crate::touch;
use crate::{Theme, Translator, theme, translator};

/// How far each way of a node its slider reaches for screen readers, and how far past a
/// graph's edges the pointer still reaches a node there where the graph says so
/// ([`Graph::beyond`]): the outer edge of darktable's nodes, rings of radius 4, 3 wide.
pub(super) const REACH: f32 = 7.0;
/// How dim a disabled graph is, as a disabled slider row.
const DISABLED: f32 = 0.6;
/// How far a node's value is from the ground before it has a bar.
const BARLESS: f32 = 1e-6;

/// What a graph on the core supplies: where its nodes lie, what a press and a drag do,
/// what it paints under the nodes and over them, and its own action.
pub(super) trait Graph {
    /// What the graph reports.
    type Action;
    /// A drag under way, kept in egui's memory between frames.
    type Drag: Clone + Send + Sync + 'static;

    /// The graph inside its frame, where the nodes lie.
    fn area(&self) -> Rect;
    /// How far past the area's edges the pointer still reaches the graph.
    fn beyond(&self) -> f32;
    /// Whether the nodes lie round a circle, the first again past the last.
    fn wraps(&self) -> bool;
    /// Where node `k` lies across; where the graph wraps, `k` counts round the circle, so
    /// `n` is the first again and −1 the last.
    fn x_of(&self, k: i32) -> f32;
    /// Where `value` lies up the graph.
    fn y_at(&self, value: f32) -> f32;
    /// How far along the nodes `x` lies, 0 at the first and 1 at the last, or the first
    /// again a circle on where the graph wraps: where the curve's samples are read.
    fn along(&self, x: f32) -> f32;
    /// The node nearest `x` across within the graph's reach ([`nearest`]), none beyond it.
    fn nearest(&self, x: f32) -> Option<usize>;
    /// How near a node's height the pointer must be to be on it; none, anywhere up the
    /// graph.
    fn on_node(&self) -> Option<f32>;
    /// Whether a press takes the node it is on, which a double-click then resets alone;
    /// otherwise a press takes the graph as a whole and a double-click resets every node.
    fn takes_node(&self) -> bool;
    /// What screen readers hear of the graph after its name: what the keys do, on the Mac
    /// where `mac`, and whatever else the graph shows without words.
    fn description(&self, tr: &Translator, mac: bool) -> String;
    /// The curve's colour.
    fn curve_colour(&self, t: &Theme) -> Color32;
    /// The drag a press starts, on `node` where it takes one, with the nodes at `values`.
    fn press(&self, ui: &Ui, node: Option<usize>, values: &[f32]) -> Option<Self::Drag>;
    /// The drag's step this frame, the button still `down`: what it reports, and whether it
    /// is over.
    fn drag(
        &self,
        ui: &Ui,
        response: &Response,
        drag: &mut Self::Drag,
        values: &[f32],
        down: bool,
    ) -> (Option<Self::Action>, bool);
    /// The node `drag` moves, drawn larger and in the accent, `hovered` the one under the
    /// pointer.
    fn held(&self, drag: &Self::Drag, hovered: Option<usize>) -> Option<usize>;
    /// What the graph paints under the curve: its ground, grid and frame, and its own.
    fn paint_under(
        &self,
        painter: &Painter,
        t: &Theme,
        tr: &Translator,
        fade: &dyn Fn(Color32) -> Color32,
    );
    /// What the graph paints over the nodes, `pointer` where it is over the graph, `curve`
    /// the curve's value at a place across.
    fn paint_over(
        &self,
        painter: &Painter,
        t: &Theme,
        pointer: Option<Pos2>,
        curve: &dyn Fn(f32) -> f32,
        fade: &dyn Fn(Color32) -> Color32,
    );
    /// The graph's action for what the core reports.
    fn action(&self, report: Report<Self::Action>) -> Self::Action;
}

/// What the core reports in a frame, before its graph makes its own action of it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Report<A> {
    /// The graph's own drag's action.
    Drag(A),
    /// The nodes from `from` to `to`: a key's, the wheel's or a screen reader's step, done.
    Set { from: Vec<f32>, to: Vec<f32> },
    /// The node, counted from 0, back to its default.
    ResetNode(usize),
    /// Every node back to its default.
    Reset,
    /// A middle-click on the graph, which darktable's switches its view with: the graph
    /// changes nothing.
    MiddleClick,
}

impl<A> Report<A> {
    /// One report a frame: resetting wins, then a node's reset, then a move, then a
    /// middle-click.
    fn rank(&self) -> u8 {
        match self {
            Report::Reset => 0,
            Report::ResetNode(_) => 1,
            Report::Drag(_) | Report::Set { .. } => 2,
            Report::MiddleClick => 3,
        }
    }
}

/// The core of a band graph: the nodes, their names and range, the curve, and the options
/// every graph has.
pub(super) struct BandGraph<'a> {
    name: &'a str,
    values: &'a [f32],
    names: &'a [&'a str],
    range: [f32; 2],
    curve: Drawn<'a>,
    unit: Option<&'a str>,
    step: f32,
    decimals: usize,
    wheel: Wheel,
    enabled: bool,
}

impl<'a> BandGraph<'a> {
    /// `name` is the graph's full, translated name, what screen readers say; `values` the
    /// nodes', the first first, each named by `names`, within `range`, the graph's height,
    /// whose middle is the ground; one press of an arrow key moves a node by `step`.
    pub(super) fn new(
        name: &'a str,
        values: &'a [f32],
        names: &'a [&'a str],
        range: [f32; 2],
        step: f32,
    ) -> Self {
        BandGraph {
            name,
            values,
            names,
            range,
            curve: Drawn::Lines,
            unit: None,
            step,
            decimals: 2,
            wheel: Wheel::Off,
            enabled: true,
        }
    }

    /// The curve through the nodes, evenly spaced along them, at least two samples; without
    /// it the nodes are joined by straight lines.
    pub(super) fn curve(mut self, samples: &'a [f32]) -> Self {
        if samples.len() >= 2 {
            self.curve = Drawn::Samples(samples);
        }
        self
    }

    /// No curve at all.
    pub(super) fn no_curve(mut self) -> Self {
        self.curve = Drawn::Nothing;
        self
    }

    /// The message that speaks a node's value with its unit, `$value` its number; none
    /// speaks the number alone.
    pub(super) fn unit(mut self, message: &'a str) -> Self {
        self.unit = Some(message);
        self
    }

    /// How far one press of an arrow key or a notch of the wheel moves a node.
    pub(super) fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// The decimals the nodes show, two unless set: no key, notch or screen reader's step
    /// moves a node by less than the last of them.
    pub(super) fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// Where the graph takes the scroll wheel, as a slider row does; never unless set.
    pub(super) fn wheel(mut self, wheel: Wheel) -> Self {
        self.wheel = wheel;
        self
    }

    /// A disabled graph is dimmed and ignores input.
    pub(super) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Whether the graph takes input, not dimmed.
    pub(super) fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// The graph's full name.
    pub(super) fn name(&self) -> &'a str {
        self.name
    }

    /// The first node's full name.
    pub(super) fn first_name(&self) -> &'a str {
        self.names.first().copied().unwrap_or_default()
    }

    /// The range the nodes take, the graph's height.
    pub(super) fn range(&self) -> [f32; 2] {
        self.range
    }

    /// How many nodes the graph has.
    pub(super) fn len(&self) -> usize {
        self.values.len()
    }

    /// A value within the range, the ground where it is not a number.
    pub(super) fn within(&self, v: f32) -> f32 {
        let [low, high] = self.range;
        if v.is_finite() {
            v.clamp(low, high)
        } else {
            ground(self.range)
        }
    }

    /// The curve's value at `along` the nodes ([`Graph::along`]): the caller's samples, or
    /// straight lines between the nodes at `values`, round the circle where `wraps`.
    pub(super) fn height_at(&self, values: &[f32], along: f32, wraps: bool) -> f32 {
        let (samples, periodic) = match self.curve {
            Drawn::Samples(samples) => (samples, false),
            Drawn::Lines | Drawn::Nothing => (values, wraps),
        };
        // Straight lines round the circle run from the last node back to the first.
        let last = if periodic {
            samples.len()
        } else {
            samples.len() - 1
        };
        let at = along * last as f32;
        let i = (at as usize).min(last - 1);
        let next = samples[(i + 1) % samples.len()];
        samples[i] + (next - samples[i]) * (at - i as f32)
    }

    /// A step's move, never less than the last decimal shown, as a slider row's.
    fn nudge(&self, delta: f32) -> f32 {
        let resolution = 10f32.powi(-(self.decimals as i32));
        if delta != 0.0 && delta.abs() < resolution {
            resolution.copysign(delta)
        } else {
            delta
        }
    }

    /// The nodes with node `i` at `to`, within the range, if that moves it.
    fn set<A>(&self, values: &[f32], i: usize, to: f32) -> Option<Report<A>> {
        let to = self.within(to);
        (to != values[i]).then(|| {
            let mut moved = values.to_vec();
            moved[i] = to;
            Report::Set {
                from: values.to_vec(),
                to: moved,
            }
        })
    }

    /// Shows the graph `graph` supplies in `outer`, its id `id`, and reports what the user
    /// did to it this frame. The graph has laid itself out and has at least two nodes.
    #[expect(
        clippy::too_many_lines,
        reason = "one widget's input and its drawing, in the order egui needs them"
    )]
    pub(super) fn show<G: Graph>(
        &self,
        ui: &mut Ui,
        id: Id,
        outer: Rect,
        graph: &G,
    ) -> Option<G::Action> {
        let t = theme(ui.ctx());
        let tr = translator(ui.ctx());
        let n = self.values.len();
        let area = graph.area();
        // A value that is not a number reads as the ground; none lies past the graph.
        let values: Vec<f32> = self.values.iter().map(|&v| self.within(v)).collect();

        let mut state: State<G::Drag> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        state.selected = state.selected.filter(|&s| s < n);
        state.drag = state
            .drag
            .filter(|drag| graph.held(drag, None).is_none_or(|node| node < n));
        let sense = if self.enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let response = ui.interact(area.expand(graph.beyond()), id, sense);
        touch::disabled(&response, !self.enabled);
        let down = response.is_pointer_button_down_on();
        let pressed = down && ui.input(|i| i.pointer.primary_pressed());
        let mut reports = Vec::new();
        // The node the pointer is nearest across, and the one it is on.
        let at = ui
            .input(|i| i.pointer.interact_pos())
            .filter(|&p| area.contains(p));
        let nearest = at.and_then(|p| graph.nearest(p.x));
        let on = at.and_then(|p| hit(graph, p, &values));

        // The pointer: a press starts the graph's drag, of the node it is on where the graph
        // takes one; a double-click resets that node, or every node; a middle-click is
        // only reported.
        if self.enabled {
            let taken = on.filter(|_| graph.takes_node());
            if pressed {
                if !response.has_focus() {
                    response.request_focus();
                }
                if taken.is_some() {
                    state.selected = taken;
                }
                state.drag = graph.press(ui, taken, &values);
            }
            if response.clicked_by(PointerButton::Middle) {
                reports.push(Report::MiddleClick);
            }
            if response.double_clicked() {
                state.drag = None;
                reports.push(taken.map_or(Report::Reset, Report::ResetNode));
            } else if let Some(drag) = state.drag.as_mut() {
                let (action, over) = graph.drag(ui, &response, drag, &values, down);
                reports.extend(action.map(Report::Drag));
                if over {
                    state.drag = None;
                }
            }
            // The wheel steps the node nearest the pointer, as its slider's wheel does;
            // `notches` runs every frame, as a slider's does, so it drops what was left of
            // a notch once the pointer leaves the graph.
            let turned = notches(ui, id, area, self.wheel, state.drag.is_none());
            if let (Some(node), Some(turned)) = (nearest, turned) {
                let value = turned
                    .steps
                    .iter()
                    .fold(values[node], |value, &(notches, steps)| {
                        self.within(value + notches as f32 * self.nudge(steps as f32 * self.step))
                    });
                state.selected = Some(node);
                reports.extend(self.set(&values, node, value));
                response.request_focus();
            }
        } else {
            state.drag = None;
        }

        // Keys: only those the app leaves a focused control, none with Ctrl but the arrows'
        // tenth of a step (`docs/gui.md`, Keyboard and actions).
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
            let os = ui.ctx().os();
            // Each press in order, with its own modifiers: a node's move is held to the range
            // before the next, and a key that chooses a node chooses it for the moves after
            // it. No arrow moves a node during a drag, whose release would report the drag's
            // values after the key's. Keys with Ctrl but the arrows' tenth, and Alt's
            // elsewhere, are the app's.
            let dragging = state.drag.is_some();
            let mut chosen = state.selected.unwrap_or(0);
            let mut moved = values.clone();
            let mut taken = false;
            let keys = [
                Key::ArrowUp,
                Key::ArrowRight,
                Key::ArrowDown,
                Key::ArrowLeft,
                Key::Home,
                Key::End,
                Key::PageUp,
                Key::PageDown,
            ];
            ui.input_mut(|i| {
                take_presses(i, &keys, |key, modifiers| {
                    let steps = match key {
                        Key::ArrowUp | Key::ArrowRight => 1.0,
                        Key::ArrowDown | Key::ArrowLeft => -1.0,
                        _ => 0.0,
                    };
                    if steps != 0.0 {
                        let Some(scale) = key_scale(os, modifiers) else {
                            return false;
                        };
                        if !dragging {
                            let to = moved[chosen] + self.nudge(steps * scale as f32 * self.step);
                            moved[chosen] = self.within(to);
                        }
                    } else if modifiers.command || modifiers.ctrl {
                        return false;
                    } else {
                        chosen = match key {
                            Key::Home => 0,
                            Key::End => n - 1,
                            Key::PageUp => chosen.saturating_sub(1),
                            _ => (chosen + 1).min(n - 1),
                        };
                    }
                    taken = true;
                    true
                });
            });
            // Once a press, as the curve resets.
            let (reset, shift) = ui.input(|i| {
                let command = i.modifiers.command || i.modifiers.ctrl;
                let delete =
                    !command && (pressed_once(i, Key::Delete) || pressed_once(i, Key::Backspace));
                (delete, i.modifiers.shift)
            });
            if taken || reset {
                state.selected = Some(chosen);
            }
            if reset {
                state.drag = None;
                reports.push(if shift {
                    Report::Reset
                } else {
                    Report::ResetNode(chosen)
                });
            } else if moved != values {
                reports.push(Report::Set {
                    from: values.clone(),
                    to: moved,
                });
            }
        }

        // What screen readers hear: the graph as a group of sliders, one per node, the
        // chosen one active; its description as the graph gives it.
        let description = graph.description(&tr, ui.ctx().os() == OperatingSystem::Mac);
        response.widget_info(|| WidgetInfo::labeled(Role::Group, self.enabled, self.name));
        let active = state.selected.map(|s| node_id(id, s).accesskit_id());
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_description(description);
            if let Some(active) = active {
                node.set_active_descendant(active);
            }
        });
        let nodes_ui = ui.new_child(UiBuilder::new().max_rect(outer).accessibility_parent(id));
        let [low, high] = self.range;
        for (i, &value) in values.iter().enumerate() {
            let centre = pos2(graph.x_of(i as i32), graph.y_at(value));
            let node = nodes_ui.interact(
                Rect::from_center_size(centre, Vec2::splat(2.0 * REACH)),
                node_id(id, i),
                Sense::hover(),
            );
            let name = self.names.get(i).copied().unwrap_or_default();
            node.widget_info(|| WidgetInfo::slider(self.enabled, f64::from(value), name));
            let number = tr.format_number(f64::from(value), self.decimals, true);
            let spoken = match self.unit {
                Some(unit) => {
                    let mut args = Args::new();
                    args.set("value", number);
                    tr.text_with(unit, Some(&args))
                }
                None => number,
            };
            let step = f64::from(self.step);
            ui.ctx().accesskit_node_builder(node.id, |node| {
                node.set_value(spoken);
                node.set_min_numeric_value(f64::from(low));
                node.set_max_numeric_value(f64::from(high));
                node.set_numeric_value_step(step);
                node.add_action(Action::SetValue);
                node.add_action(Action::Increment);
                node.add_action(Action::Decrement);
            });
            if self.enabled
                && let Some(to) = asked(ui, node.id, value, self.step, |d| self.nudge(d))
                && let Some(report) = self.set(&values, i, to)
            {
                state.selected = Some(i);
                reports.push(report);
            }
        }

        // Drawing.
        if ui.is_rect_visible(outer) {
            let fade = |c: Color32| {
                if self.enabled {
                    c
                } else {
                    c.gamma_multiply(DISABLED)
                }
            };
            let painter = ui.painter_at(outer);
            let pointer = under_pointer(ui, area, Some(id))
                .then(|| ui.input(|i| i.pointer.hover_pos()))
                .flatten()
                .filter(|_| self.enabled);
            let hovered = pointer.and_then(|p| hit(graph, p, &values));
            let held = (state.drag.as_ref()).and_then(|drag| graph.held(drag, hovered));
            let focused = response.has_focus();
            let dragging = state.drag.is_some();
            let wraps = graph.wraps();
            let curve = |x: f32| self.within(self.height_at(&values, graph.along(x), wraps));

            graph.paint_under(&painter, &t, &tr, &fade);
            // The curve, the bars and the nodes; inside the graph where it wraps, as
            // darktable clips them.
            let inside = if wraps {
                painter.with_clip_rect(area)
            } else {
                painter.clone()
            };
            if !matches!(self.curve, Drawn::Nothing) {
                let columns = area.width().ceil().max(2.0) as usize;
                let line: Vec<Pos2> = (0..=columns)
                    .map(|k| {
                        let x = area.left() + area.width() * k as f32 / columns as f32;
                        pos2(x, graph.y_at(curve(x)))
                    })
                    .collect();
                let colour = fade(graph.curve_colour(&t));
                inside.line(line, Stroke::new(t.sizes.curve_line, colour));
            }
            let drawn = drawn(graph, &values, CurvePoint::size(&t.sizes));
            let ground = ground([low, high]);
            for &(i, p) in &drawn {
                if (values[i] - ground).abs() > BARLESS {
                    inside.line_segment(
                        [pos2(p.x, graph.y_at(ground)), p],
                        Stroke::new(t.sizes.curve_bar, fade(t.colors.slider_fill)),
                    );
                }
            }
            for &(i, p) in &drawn {
                CurvePoint {
                    hovered: hovered == Some(i),
                    dragged: held == Some(i),
                    chosen: (focused || dragging) && state.selected == Some(i),
                    lit: held == Some(i),
                    focused,
                }
                .paint(&inside, p, &t, fade);
            }
            // With no node chosen yet, the graph itself shows the focus.
            if focused && state.selected.is_none() {
                focus_ring(&painter, area, &t);
            }
            graph.paint_over(&painter, &t, pointer, &curve, &fade);
        }

        if !reports.is_empty() {
            // The caller applies what the graph reported; draw it on the next frame.
            ui.ctx().request_repaint();
        }
        ui.data_mut(|d| d.insert_temp(id, state));
        response.tip(tr.text("equalizer-tip"));

        reports.sort_by_key(Report::rank);
        reports
            .into_iter()
            .next()
            .map(|report| graph.action(report))
    }
}

/// The middle of a graph's `range`, its ground: where its bars rise from, its line drawn,
/// and the value one that is not a number becomes.
pub(super) fn ground([low, high]: [f32; 2]) -> f32 {
    (low + high) / 2.0
}

/// Each node where it lies, and where the graph wraps again a circle either side, as
/// darktable draws the first at both ends, where any of a node `size` across shows.
fn drawn<G: Graph>(graph: &G, values: &[f32], size: f32) -> Vec<(usize, Pos2)> {
    let n = values.len() as i32;
    let place = |i: usize, k: i32| (i, pos2(graph.x_of(k), graph.y_at(values[i])));
    if graph.wraps() {
        let area = graph.area();
        let shows = area.width() / 2.0 + size;
        (-1..=n)
            .map(|k| place(k.rem_euclid(n) as usize, k))
            .filter(|(_, p)| (p.x - area.center().x).abs() <= shows)
            .collect()
    } else {
        (0..n).map(|k| place(k as usize, k)).collect()
    }
}

/// The node a pointer at `p` is on: the nearest across within the graph's reach, and
/// within its reach of the node's height where it has one.
fn hit<G: Graph>(graph: &G, p: Pos2, values: &[f32]) -> Option<usize> {
    graph.nearest(p.x).filter(|&i| {
        (graph.on_node()).is_none_or(|reach| (graph.y_at(values[i]) - p.y).abs() < reach)
    })
}

/// The node nearest `x` across, of `n` nodes `spacing` apart from the first at `first`:
/// round the circle where they `wrap`, as darktable's `(x − x₀) / spacing + 0.5`, else the
/// end node past either end.
pub(super) fn nearest(x: f32, first: f32, spacing: f32, n: usize, wrap: bool) -> usize {
    let k = ((x - first) / spacing).round() as i32;
    if wrap {
        k.rem_euclid(n as i32) as usize
    } else {
        k.clamp(0, n as i32 - 1) as usize
    }
}

/// The curve the graph draws.
#[derive(Clone, Copy)]
enum Drawn<'a> {
    /// The caller's samples, evenly spaced along the nodes.
    Samples(&'a [f32]),
    /// Straight lines between the nodes.
    Lines,
    Nothing,
}

/// What the graph keeps between frames, in egui's memory. Never a value the caller owns.
#[derive(Clone, Debug)]
struct State<D> {
    /// The node the keys act on.
    selected: Option<usize>,
    drag: Option<D>,
}

impl<D> Default for State<D> {
    fn default() -> Self {
        State {
            selected: None,
            drag: None,
        }
    }
}

/// A screen reader's step of node `id`, moved as `nudge` moves a key's, or the value it
/// typed.
pub(super) fn asked(
    ui: &Ui,
    id: Id,
    value: f32,
    step: f32,
    nudge: impl Fn(f32) -> f32,
) -> Option<f32> {
    let (more, less, typed) = ui.input(|i| {
        (
            i.num_accesskit_action_requests(id, Action::Increment),
            i.num_accesskit_action_requests(id, Action::Decrement),
            i.accesskit_action_requests(id, Action::SetValue)
                .filter_map(|request| match request.data {
                    Some(ActionData::NumericValue(v)) => Some(v),
                    _ => None,
                })
                .last(),
        )
    });
    if let Some(typed) = typed {
        Some(typed as f32)
    } else if more != less {
        Some(value + nudge((more as f32 - less as f32) * step))
    } else {
        None
    }
}

pub(super) fn node_id(graph: Id, index: usize) -> Id {
    graph.with(("node", index))
}

#[cfg(test)]
mod tests;
