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

//! The hue curve: the colour equalizer's graph of one curve's nodes, as darktable draws it
//! over its sliders (`src/iop/colorequal.c`, `_iop_colorequalizer_draw` and the `_area_*`
//! callbacks), in Apertrust's theme. The nodes lie evenly spaced along the hue circle
//! across the graph, the first where the caller says ([`HueCurve::offset`]), the first
//! drawn again a circle on; each sits at its value, the graph's height spanning its range,
//! with a bar from the ground, the range's middle, to it. Through them the curve the
//! caller gives, the one the operation renders; behind them what the caller paints, and
//! under the graph its hue strip.
//!
//! It knows no hue, no interpolation and no colour: the caller gives the nodes, the curve
//! sampled over one circle from the first node, where that node sits, and the colours.
//!
//! - **Pointer:** as darktable's (`_area_motion_notify_callback`,
//!   `_area_button_press_callback`), the node nearest the pointer across is the one it is
//!   on while within 10 points of its height, and drawn larger. A press on it and a drag
//!   move it to the pointer's height, within the graph. A double-click resets it, or every
//!   node where the pointer is on none (`_area_reset_nodes`), as the tooltip says. The
//!   wheel steps the nearest node as its slider's wheel does (`_area_scrolled_callback`).
//! - **Keys:** Tab focuses the graph. Page Up and Page Down choose the previous and the
//!   next node, Home and End the first and the last; the arrow keys move the chosen one by
//!   its step (Shift ten steps, Ctrl a tenth, Option on the Mac), up and right raising it,
//!   never by less than the last decimal shown, each press with the modifiers it came with
//!   and held within the range before the next, none during a drag; Delete resets it and
//!   Shift with Delete resets them all. Other keys with Ctrl, and the arrows with another
//!   of the app's modifiers, are left to the app.
//! - **Screen readers:** the graph is a group named by its full name, described by its
//!   keys; each node is a slider named by its node, the chosen one active.
//!
//! A drag reports every change and once more, marked done, on release, so history merges
//! it into one step.
//!
//! It is a graph on the band graph ([`BandGraph`]), which owns the nodes, the keys, the
//! wheel, the screen readers' sliders and the double-click; the graph supplies its nodes'
//! places round the circle, its drag of one node, its background, grid and hue strip.
//!
//! [`BandGraph`]: super::band_graph::BandGraph

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{
    Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::band_graph::{self, BandGraph, Graph, Report};
use super::wheel::Wheel;
use crate::{Theme, Translator, theme};

/// The graph's height over its width.
const ASPECT: f32 = 0.5;
/// How near a node's height the pointer is on it: darktable's 10 points.
const ON_NODE: f32 = 10.0;
/// darktable's grid, 8 × 8 (`dt_draw_grid`).
const GRID: usize = 8;
/// One key press, unless the caller sets it.
const STEP: f32 = 1.0;

/// What the user did to the graph this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum HueCurveAction {
    /// The node, counted from 0, the first first, to `value`: a drag's every change and
    /// once more, `done`, on release; a key's, the wheel's or a screen reader's step, done.
    Move { node: usize, value: f32, done: bool },
    /// The node back to its default.
    ResetNode(usize),
    /// Every node back to its default.
    Reset,
    /// A middle-click on the graph, which switches the tool's view as darktable's does; the
    /// graph changes nothing.
    MiddleClick,
}

pub struct HueCurve<'a> {
    graph: BandGraph<'a>,
    offset: f32,
    strip: Option<&'a [Color32]>,
    background: Option<(&'a [Color32], usize)>,
}

impl<'a> HueCurve<'a> {
    /// `name` is the graph's full, translated name ("Colour Equalizer, curve"): what screen
    /// readers say, and with the first node's its id. `nodes` are their values, the first
    /// first, each named by `names`, its node's full name; `range` is what each can take,
    /// the graph's height, its ground in the middle.
    pub fn new(name: &'a str, nodes: &'a [f32], names: &'a [&'a str], range: [f32; 2]) -> Self {
        HueCurve {
            graph: BandGraph::new(name, nodes, names, range, STEP),
            offset: 0.0,
            strip: None,
            background: None,
        }
    }

    /// The curve through the nodes, at evenly spaced hues over one circle from the first
    /// node to it again, at least two; without it the nodes are joined by straight lines.
    pub fn curve(mut self, samples: &'a [f32]) -> Self {
        self.graph = self.graph.curve(samples);
        self
    }

    /// No curve at all, as where the tool's code failed to give one.
    pub fn no_curve(mut self) -> Self {
        self.graph = self.graph.no_curve();
        self
    }

    /// Where the first node sits across the graph, a share of its width, 0 unless set: the
    /// colour equalizer's Range shift over 360°.
    pub fn offset(mut self, offset: f32) -> Self {
        if offset.is_finite() {
            self.offset = offset;
        }
        self
    }

    /// The strip under the graph, colours evenly spaced from its start to its end; none
    /// draws no strip.
    pub fn strip(mut self, colours: &'a [Color32]) -> Self {
        if colours.len() >= 2 {
            self.strip = Some(colours);
        }
        self
    }

    /// The graph's background, a grid's corners row by row from the top, `columns` a row;
    /// none, or one that is no grid, paints the sunken ground.
    pub fn background(mut self, colours: &'a [Color32], columns: usize) -> Self {
        if columns >= 2 && colours.len() >= 2 * columns && colours.len().is_multiple_of(columns) {
            self.background = Some((colours, columns));
        }
        self
    }

    /// The message that speaks a node's value with its unit, `$value` its number
    /// ("unit-degrees-value"); none speaks the number alone.
    pub fn unit(mut self, message: &'a str) -> Self {
        self.graph = self.graph.unit(message);
        self
    }

    /// How far one press of an arrow key or a notch of the wheel moves a node: 1 unless set.
    pub fn step(mut self, step: f32) -> Self {
        self.graph = self.graph.step(step);
        self
    }

    /// The decimals the nodes show, two unless set: no key, notch or screen reader's step
    /// moves a node by less than the last of them, as a slider row's never does.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.graph = self.graph.decimals(decimals);
        self
    }

    /// Where the graph takes the scroll wheel, as a slider row does; never unless set.
    pub fn wheel(mut self, wheel: Wheel) -> Self {
        self.graph = self.graph.wheel(wheel);
        self
    }

    /// A disabled graph is dimmed and ignores input.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.graph = self.graph.enabled(enabled);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Option<HueCurveAction> {
        let t = theme(ui.ctx());
        let id = ui.make_persistent_id(("hue curve", self.graph.name(), self.graph.first_name()));
        let n = self.graph.len();
        let [low, high] = self.graph.range();
        if n < 2 || low.partial_cmp(&high) != Some(std::cmp::Ordering::Less) {
            return None;
        }

        // The graph across the whole width, as darktable aligns it with the sliders; the
        // hue strip under it.
        let width = ui.available_width();
        let graph_height = width * ASPECT;
        let (outer, _) = ui.allocate_exact_size(
            vec2(width, graph_height + t.spacing.xs + t.spacing.m),
            Sense::hover(),
        );
        if width <= 0.0 {
            return None;
        }
        let plot = Plot {
            area: Rect::from_min_size(outer.min, vec2(width, graph_height)),
            offset: self.offset,
            n,
            range: self.graph.range(),
        };
        self.graph.show(ui, id, outer, &Hue { curve: &self, plot })
    }
}

/// The hue curve on the band graph: its nodes round the circle, its drag of one node, its
/// background and grid under the curve and its hue strip under the graph.
struct Hue<'c, 'a> {
    curve: &'c HueCurve<'a>,
    plot: Plot,
}

impl Graph for Hue<'_, '_> {
    type Action = HueCurveAction;
    type Drag = Drag;

    fn area(&self) -> Rect {
        self.plot.area
    }

    fn beyond(&self) -> f32 {
        0.0
    }

    fn wraps(&self) -> bool {
        true
    }

    fn x_of(&self, k: i32) -> f32 {
        self.plot.x_of(k)
    }

    fn y_at(&self, value: f32) -> f32 {
        self.plot.y_at(value)
    }

    fn along(&self, x: f32) -> f32 {
        self.plot.circle_at(x)
    }

    fn nearest(&self, x: f32) -> Option<usize> {
        Some(self.plot.nearest(x))
    }

    fn on_node(&self) -> Option<f32> {
        Some(ON_NODE)
    }

    fn takes_node(&self) -> bool {
        true
    }

    fn description(&self, tr: &Translator, mac: bool) -> String {
        tr.text(if mac {
            "hue-curve-keys-mac"
        } else {
            "hue-curve-keys"
        })
    }

    fn curve_colour(&self, t: &Theme) -> Color32 {
        t.colors.text
    }

    /// A press on a node starts a drag of it.
    fn press(&self, _: &Ui, node: Option<usize>, values: &[f32]) -> Option<Drag> {
        node.map(|node| Drag {
            node,
            value: values[node],
            moved: false,
        })
    }

    /// The node to the pointer's height; the release ends the drag.
    fn drag(
        &self,
        ui: &Ui,
        _: &Response,
        drag: &mut Drag,
        _: &[f32],
        down: bool,
    ) -> (Option<HueCurveAction>, bool) {
        let mut action = None;
        if let Some(at) = ui.input(|i| i.pointer.interact_pos()) {
            let value = self.plot.value_at(at.y);
            if value != drag.value {
                drag.value = value;
                drag.moved = true;
                action = Some(drag.action(false));
            }
        }
        if !down {
            // One action a frame: the step this frame took ends the gesture with it.
            return (drag.moved.then(|| drag.action(true)), true);
        }
        (action, false)
    }

    fn held(&self, drag: &Drag, _: Option<usize>) -> Option<usize> {
        Some(drag.node)
    }

    /// The background, or the sunken ground; the grid, the frame and the ground line.
    fn paint_under(
        &self,
        painter: &Painter,
        t: &Theme,
        _: &Translator,
        fade: &dyn Fn(Color32) -> Color32,
    ) {
        let area = self.plot.area;
        match self.curve.background {
            Some((colours, columns)) => {
                painter.add(grid_mesh(area, colours, columns, &fade));
            }
            None => {
                painter.rect_filled(area, 0.0, t.colors.sunken);
            }
        }
        let grid = Stroke::new(t.shape.hairline, t.colors.divider);
        for k in 1..GRID {
            let f = k as f32 / GRID as f32;
            painter.vline(area.left() + f * area.width(), area.y_range(), grid);
            painter.hline(area.x_range(), area.top() + f * area.height(), grid);
        }
        painter.rect_stroke(area, 0.0, grid, StrokeKind::Inside);
        painter.hline(
            area.x_range(),
            self.plot.y_at(band_graph::ground(self.plot.range)),
            Stroke::new(t.shape.hairline, fade(t.colors.text_secondary)),
        );
    }

    /// The hue strip under the graph.
    fn paint_over(
        &self,
        painter: &Painter,
        t: &Theme,
        _: Option<Pos2>,
        _: &dyn Fn(f32) -> f32,
        fade: &dyn Fn(Color32) -> Color32,
    ) {
        if let Some(strip) = self.curve.strip {
            let area = self.plot.area;
            let under = Rect::from_min_size(
                pos2(area.left(), area.bottom() + t.spacing.xs),
                vec2(area.width(), t.spacing.m),
            );
            let colours: Vec<Color32> = strip.iter().chain(strip).copied().collect();
            painter.add(grid_mesh(under, &colours, strip.len(), &fade));
        }
    }

    fn action(&self, report: Report<HueCurveAction>) -> HueCurveAction {
        match report {
            Report::Drag(action) => action,
            // One node moves at a time but for several keys in one frame, of which the
            // first node's move is reported.
            Report::Set { from, to } => {
                let node = (0..to.len()).find(|&i| to[i] != from[i]).unwrap_or(0);
                HueCurveAction::Move {
                    node,
                    value: to[node],
                    done: true,
                }
            }
            Report::ResetNode(i) => HueCurveAction::ResetNode(i),
            Report::Reset => HueCurveAction::Reset,
            Report::MiddleClick => HueCurveAction::MiddleClick,
        }
    }
}

/// The graph's area, and how hues and values map onto it.
struct Plot {
    area: Rect,
    /// Where the first node sits across, a share of the width.
    offset: f32,
    n: usize,
    range: [f32; 2],
}

impl Plot {
    /// Where node `k` lies across, `k` counted around the circle, so `n` is the first again.
    fn x_of(&self, k: i32) -> f32 {
        self.area.left() + (self.offset + k as f32 / self.n as f32) * self.area.width()
    }

    /// How far round the circle from the first node `x` lies, from 0 to 1.
    fn circle_at(&self, x: f32) -> f32 {
        ((x - self.area.left()) / self.area.width() - self.offset).rem_euclid(1.0)
    }

    /// The node nearest `x` across, darktable's `(x − x₀) / spacing + 0.5` round the circle.
    fn nearest(&self, x: f32) -> usize {
        let spacing = self.area.width() / self.n as f32;
        band_graph::nearest(x, self.x_of(0), spacing, self.n, true)
    }

    /// The range's top at the graph's top, its bottom at its foot.
    fn y_at(&self, value: f32) -> f32 {
        let [low, high] = self.range;
        self.area.top() + (high - value) / (high - low) * self.area.height()
    }

    /// The value at height `y`, within the range.
    fn value_at(&self, y: f32) -> f32 {
        let [low, high] = self.range;
        let share = ((y - self.area.top()) / self.area.height()).clamp(0.0, 1.0);
        high - share * (high - low)
    }
}

/// A drag under way: the node, and the value it has moved it to, unrounded, whatever the
/// caller rounds what it shows to.
#[derive(Clone, Debug)]
struct Drag {
    node: usize,
    value: f32,
    moved: bool,
}

impl Drag {
    fn action(&self, done: bool) -> HueCurveAction {
        HueCurveAction::Move {
            node: self.node,
            value: self.value,
            done,
        }
    }
}

/// `rect` filled from a grid of colours at its corners, row by row from the top, `columns`
/// a row, each blended across its cell: colours that are data, not tokens.
fn grid_mesh(
    rect: Rect,
    colours: &[Color32],
    columns: usize,
    fade: &impl Fn(Color32) -> Color32,
) -> Shape {
    let rows = colours.len() / columns;
    let mut mesh = Mesh::default();
    for (k, &colour) in colours.iter().enumerate() {
        let (row, column) = (k / columns, k % columns);
        let pos = pos2(
            rect.left() + rect.width() * column as f32 / (columns - 1) as f32,
            rect.top() + rect.height() * row as f32 / (rows - 1) as f32,
        );
        mesh.vertices.push(Vertex {
            pos,
            uv: WHITE_UV,
            color: fade(colour),
        });
    }
    for row in 0..rows - 1 {
        for column in 0..columns - 1 {
            let a = (row * columns + column) as u32;
            let (b, c, d) = (a + 1, a + columns as u32 + 1, a + columns as u32);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(a, c, d);
        }
    }
    Shape::mesh(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plot(offset: f32) -> Plot {
        Plot {
            area: Rect::from_min_size(pos2(0.0, 10.0), vec2(320.0, 160.0)),
            offset,
            n: 8,
            range: [-180.0, 180.0],
        }
    }

    #[test]
    fn the_graph_maps_darktable_s_axes() {
        let plot = plot(0.0);
        assert_eq!(plot.x_of(0), 0.0);
        assert_eq!(plot.x_of(2), 80.0);
        assert_eq!(plot.x_of(8), 320.0);
        assert_eq!(plot.y_at(180.0), 10.0);
        assert_eq!(plot.y_at(0.0), 90.0);
        assert_eq!(plot.y_at(-180.0), 170.0);
        assert_eq!(plot.value_at(50.0), 90.0);
        // Past the graph, its ends.
        assert_eq!(plot.value_at(0.0), 180.0);
        assert_eq!(plot.value_at(500.0), -180.0);
    }

    #[test]
    fn the_nearest_node_wraps_round_the_circle() {
        let plot = plot(0.0);
        assert_eq!(plot.nearest(19.0), 0);
        assert_eq!(plot.nearest(21.0), 1);
        // Near the end, the first node drawn again.
        assert_eq!(plot.nearest(310.0), 0);
        assert_eq!(plot.nearest(290.0), 7);
    }

    #[test]
    fn node_placement_shifts_the_nodes_and_the_curve() {
        // A placement of −23°: the first node just before the start, drawn again just
        // before the end.
        let plot = plot(-23.0 / 360.0);
        assert!((plot.x_of(0) + 320.0 * 23.0 / 360.0).abs() < 1e-3);
        assert_eq!(plot.nearest(305.0), 0);
        assert!((plot.circle_at(plot.x_of(0))).abs() < 1e-6);
        assert!((plot.circle_at(plot.x_of(4)) - 0.5).abs() < 1e-6);
    }
}
