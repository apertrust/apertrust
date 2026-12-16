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

//! The core's own tests, on a graph of eight nodes with none of an equalizer's parts, as a
//! later graph on it would be: the hit test with and without wrap, the keys, the wheel, the
//! double-click and the screen reader's sliders.

use egui::accesskit::{Action, ActionData, ActionRequest, Role};
use egui::{
    Color32, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, Painter, Pos2, Rect,
    Response, Sense, TouchPhase, Ui, pos2, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::{BandGraph, Graph, Report, hit, nearest};
use crate::components::{Wheel, set_wheel_scrolls_panel};
use crate::testing::harness;
use crate::{Builtin, Theme, Translator};

const NAME: &str = "Test graph";
const NODES: [&str; 8] = ["0", "1", "2", "3", "4", "5", "6", "7"];
const RANGE: [f32; 2] = [-4.0, 4.0];
/// How near a node's height the pointer is on it.
const ON_NODE: f32 = 10.0;

/// Eight nodes across `area`, evenly from end to end or, where it wraps, round a circle
/// from its start; a press takes the node it is on, or the graph as a whole.
struct Test {
    area: Rect,
    wraps: bool,
    takes_node: bool,
}

impl Test {
    fn spacing(&self) -> f32 {
        let gaps = if self.wraps { 8.0 } else { 7.0 };
        self.area.width() / gaps
    }
}

impl Graph for Test {
    type Action = Report<()>;
    type Drag = ();

    fn area(&self) -> Rect {
        self.area
    }
    fn beyond(&self) -> f32 {
        0.0
    }
    fn wraps(&self) -> bool {
        self.wraps
    }
    fn x_of(&self, k: i32) -> f32 {
        self.area.left() + k as f32 * self.spacing()
    }
    fn y_at(&self, value: f32) -> f32 {
        self.area.center().y - value / (RANGE[1] - RANGE[0]) * self.area.height()
    }
    fn along(&self, x: f32) -> f32 {
        ((x - self.area.left()) / self.area.width()).clamp(0.0, 1.0)
    }
    fn nearest(&self, x: f32) -> Option<usize> {
        Some(nearest(x, self.x_of(0), self.spacing(), 8, self.wraps))
    }
    fn on_node(&self) -> Option<f32> {
        Some(ON_NODE)
    }
    fn takes_node(&self) -> bool {
        self.takes_node
    }
    fn description(&self, _: &Translator, _: bool) -> String {
        String::new()
    }
    fn curve_colour(&self, t: &Theme) -> Color32 {
        t.colors.text
    }
    fn press(&self, _: &Ui, _: Option<usize>, _: &[f32]) -> Option<()> {
        None
    }
    fn drag(
        &self,
        _: &Ui,
        _: &Response,
        (): &mut (),
        _: &[f32],
        _: bool,
    ) -> (Option<Self::Action>, bool) {
        (None, true)
    }
    fn held(&self, (): &(), _: Option<usize>) -> Option<usize> {
        None
    }
    fn paint_under(&self, _: &Painter, _: &Theme, _: &Translator, _: &dyn Fn(Color32) -> Color32) {}
    fn paint_over(
        &self,
        _: &Painter,
        _: &Theme,
        _: Option<Pos2>,
        _: &dyn Fn(f32) -> f32,
        _: &dyn Fn(Color32) -> Color32,
    ) {
    }
    fn action(&self, report: Report<Report<()>>) -> Report<()> {
        match report {
            Report::Drag(report) => report,
            Report::Set { from, to } => Report::Set { from, to },
            Report::ResetNode(i) => Report::ResetNode(i),
            Report::Reset => Report::Reset,
            Report::MiddleClick => Report::MiddleClick,
        }
    }
}

/// The graph's nodes, whether it wraps and takes a node, and what it reported, applied as
/// a caller would.
struct State {
    values: Vec<f32>,
    wraps: bool,
    takes_node: bool,
    reports: Vec<Report<()>>,
}

fn graph_with(values: [f32; 8], wraps: bool, takes_node: bool) -> Harness<'static, State> {
    let state = State {
        values: values.to_vec(),
        wraps,
        takes_node,
        reports: Vec::new(),
    };
    let mut harness = harness()
        .with_size(vec2(320.0, 200.0))
        // Frames a sixtieth of a second apart, so two clicks make a double-click (0.3 s).
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            crate::install(ctx, Theme::builtin(Builtin::Dark));
            // The wheel over the graph changes it plain.
            set_wheel_scrolls_panel(ctx, false);
        })
        .build_ui_state(
            |ui, state: &mut State| {
                let (outer, _) = ui.allocate_exact_size(vec2(280.0, 140.0), Sense::hover());
                let graph = Test {
                    area: outer,
                    wraps: state.wraps,
                    takes_node: state.takes_node,
                };
                let core = BandGraph::new(NAME, &state.values, &NODES, RANGE, 0.5)
                    .unit("unit-ev-value")
                    .wheel(Wheel::Pointer);
                if let Some(report) = core.show(ui, ui.make_persistent_id(NAME), outer, &graph) {
                    match &report {
                        Report::Set { to, .. } => state.values.clone_from(to),
                        Report::ResetNode(i) => state.values[*i] = 0.0,
                        Report::Reset => state.values = vec![0.0; 8],
                        Report::Drag(()) | Report::MiddleClick => {}
                    }
                    state.reports.push(report);
                }
            },
            state,
        );
    harness.run();
    harness
}

fn graph(values: [f32; 8]) -> Harness<'static, State> {
    graph_with(values, false, true)
}

fn area(harness: &Harness<'_, State>) -> Rect {
    harness.get_by_role_and_label(Role::Group, NAME).rect()
}

/// The nodes with node `i` at `to`, from `values`.
fn set(values: [f32; 8], i: usize, to: f32) -> Report<()> {
    let mut moved = values;
    moved[i] = to;
    Report::Set {
        from: values.to_vec(),
        to: moved.to_vec(),
    }
}

fn press(harness: &mut Harness<'_, State>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.step();
}

#[test]
fn the_nearest_node_wraps_only_where_the_graph_does() {
    // Eight nodes 40 apart from 0.
    assert_eq!(nearest(19.0, 0.0, 40.0, 8, false), 0);
    assert_eq!(nearest(21.0, 0.0, 40.0, 8, false), 1);
    // Past either end, the end node, or round the circle where the nodes wrap.
    assert_eq!(nearest(310.0, 0.0, 40.0, 8, false), 7);
    assert_eq!(nearest(310.0, 0.0, 40.0, 8, true), 0);
    assert_eq!(nearest(-30.0, 0.0, 40.0, 8, false), 0);
    assert_eq!(nearest(-30.0, 0.0, 40.0, 8, true), 7);
}

#[test]
fn the_pointer_is_on_a_node_only_near_its_height() {
    let values = [0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    for wraps in [false, true] {
        let graph = Test {
            area: Rect::from_min_size(pos2(0.0, 0.0), vec2(280.0, 140.0)),
            wraps,
            takes_node: true,
        };
        let node = pos2(graph.x_of(2), graph.y_at(2.0));
        assert_eq!(hit(&graph, node + vec2(3.0, 9.0), &values), Some(2));
        assert_eq!(hit(&graph, node + vec2(3.0, 11.0), &values), None);
        // At the graph's end the first node where the nodes wrap, the last where not.
        let end = pos2(279.0, graph.y_at(0.0));
        let expected = if wraps { 0 } else { 7 };
        assert_eq!(hit(&graph, end, &values), Some(expected), "wraps {wraps}");
    }
}

#[test]
fn keys_choose_a_node_move_it_and_reset() {
    let mut harness = graph([0.0; 8]);
    harness.get_by_role_and_label(Role::Group, NAME).focus();
    harness.run();
    // The first node at first; up raises it by its step, Shift ten steps, held within the
    // range.
    press(&mut harness, Modifiers::NONE, Key::ArrowUp);
    press(&mut harness, Modifiers::NONE, Key::PageDown);
    press(&mut harness, Modifiers::SHIFT, Key::ArrowRight);
    press(&mut harness, Modifiers::NONE, Key::End);
    press(&mut harness, Modifiers::NONE, Key::ArrowLeft);
    let mut values = [0.0; 8];
    let mut expected = Vec::new();
    for (i, to) in [(0, 0.5), (1, 4.0), (7, -0.5)] {
        expected.push(set(values, i, to));
        values[i] = to;
    }
    assert_eq!(harness.state().reports, expected);
    // Other keys with Ctrl are the app's, and so are the arrows with Alt.
    press(
        &mut harness,
        Modifiers::CTRL | Modifiers::COMMAND,
        Key::Home,
    );
    press(&mut harness, Modifiers::ALT, Key::ArrowUp);
    assert_eq!(harness.state().reports.len(), 3);
    // Delete resets the chosen node, Shift with it every node.
    press(&mut harness, Modifiers::NONE, Key::PageUp);
    press(&mut harness, Modifiers::NONE, Key::Delete);
    press(&mut harness, Modifiers::SHIFT, Key::Delete);
    assert_eq!(
        harness.state().reports[3..],
        [Report::ResetNode(6), Report::Reset]
    );
}

#[test]
fn the_wheel_steps_the_node_nearest_the_pointer() {
    let mut harness = graph([0.0; 8]);
    let area = area(&harness);
    // Over the fifth node across, far from its height.
    harness.hover_at(pos2(
        area.left() + 5.0 * area.width() / 7.0 + 8.0,
        area.top() + 4.0,
    ));
    harness.run();
    for up in [1.0, 1.0, -1.0] {
        harness.event(Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, up),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        harness.run_steps(12);
    }
    let values = |v: f32| {
        let mut values = [0.0; 8];
        values[5] = v;
        values
    };
    assert_eq!(
        harness.state().reports,
        [
            set(values(0.0), 5, 0.5),
            set(values(0.5), 5, 1.0),
            set(values(1.0), 5, 0.5),
        ]
    );
}

/// Double-clicks at `at`, a share of the graph across and up from its top left.
fn double_click(harness: &mut Harness<'_, State>, at: Pos2) {
    let area = area(harness);
    let at = area.min + vec2(at.x * area.width(), at.y * area.height());
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..2 {
        harness.hover_at(at);
        harness.step();
        harness.drag_at(at);
        harness.step();
        harness.drop_at(at);
        harness.step();
    }
    harness.step();
}

#[test]
fn a_double_click_resets_the_node_it_is_on_or_every_node() {
    // The first and the last node at 1, an eighth of the graph above its middle.
    let values = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    // At the graph's end, on the last node, or the first where the nodes wrap.
    for (wraps, node) in [(false, 7), (true, 0)] {
        let mut harness = graph_with(values, wraps, true);
        double_click(&mut harness, pos2(0.999, 0.5 - 1.0 / 8.0));
        assert_eq!(
            harness.state().reports,
            [Report::ResetNode(node)],
            "wraps {wraps}"
        );
    }
    // Off the nodes' heights, every node; and anywhere, where a press takes the graph.
    let mut harness = graph(values);
    double_click(&mut harness, pos2(0.5, 0.1));
    assert_eq!(harness.state().reports, [Report::Reset]);
    let mut harness = graph_with(values, false, false);
    double_click(&mut harness, pos2(0.0, 0.5 - 1.0 / 8.0));
    assert_eq!(harness.state().reports, [Report::Reset]);
}

/// A middle-click on the graph is reported and changes nothing; a primary click is not
/// reported.
#[test]
fn a_middle_click_is_reported_and_changes_nothing() {
    let values = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let mut harness = graph(values);
    for _ in 0..30 {
        harness.step();
    }
    let node = harness.get_by_role_and_label(Role::Group, NAME);
    node.click();
    harness.step();
    harness.step();
    assert_eq!(harness.state().reports, []);
    let node = harness.get_by_role_and_label(Role::Group, NAME);
    node.click_button_modifiers(egui::PointerButton::Middle, Modifiers::NONE);
    harness.step();
    harness.step();
    assert_eq!(harness.state().reports, [Report::MiddleClick]);
    assert_eq!(harness.state().values, values);
}

#[test]
fn screen_readers_hear_a_slider_for_each_node() {
    let mut harness = graph([0.0, 0.0, 0.0, 1.5, 0.0, 0.0, 0.0, 0.0]);
    let sliders: Vec<String> = (harness.query_all_by_role(Role::Slider))
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert_eq!(sliders, NODES);
    let node = harness.get_by_role_and_label(Role::Slider, "3");
    let ak = node.accesskit_node();
    assert_eq!(ak.numeric_value(), Some(1.5));
    assert_eq!(ak.min_numeric_value(), Some(-4.0));
    assert_eq!(ak.max_numeric_value(), Some(4.0));
    assert_eq!(ak.numeric_value_step(), Some(0.5));
    assert_eq!(ak.value().as_deref(), Some("+1.50 EV"));
    // Its Increment steps it, as a key would, and a value set past the range is held to
    // it; the node it set is the chosen one, the group's active descendant.
    let (target_node, target_tree) = ak.locate();
    for (action, data) in [
        (Action::Increment, None),
        (Action::SetValue, Some(ActionData::NumericValue(9.0))),
    ] {
        harness.event(Event::AccessKitActionRequest(ActionRequest {
            action,
            target_node,
            target_tree,
            data,
        }));
        harness.run();
    }
    let before = [0.0, 0.0, 0.0, 1.5, 0.0, 0.0, 0.0, 0.0];
    let mut after = before;
    after[3] = 2.0;
    assert_eq!(
        harness.state().reports,
        [set(before, 3, 2.0), set(after, 3, 4.0)]
    );
    let group = harness.get_by_role_and_label(Role::Group, NAME);
    let slider = harness.get_by_role_and_label(Role::Slider, "3");
    assert_eq!(
        group.accesskit_node().data().active_descendant(),
        Some(slider.accesskit_node().locate().0)
    );
}
