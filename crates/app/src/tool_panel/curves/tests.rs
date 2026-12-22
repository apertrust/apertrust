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

use super::equalizer_curve;
use crate::mirror::pending::{Pending, control};
use crate::testing::actions::registry;
use crate::testing::tool_panel::{GRAPH, Panel, panel, set, untouched};
use crate::tool_panel::header::Head;
use crate::tool_panel::picker_rows::Pickers;
use crate::tool_panel::processing::section;
use crate::tool_panel::*;
use apertrust_engine::session::{
    PhotoModeRef, PickerReading, ReadoutReading, Region, ToolReading, ToolState,
};
use apertrust_plugin::{Histogram, ImageContext, Percentile, ReadoutValue};
use apertrust_tools::pick::{CurveMark, Shown, Stats};
use apertrust_tools::processing::colour_balance::ColourBalance;
use apertrust_tools::processing::colour_equalizer::ColourEqualizer;
use apertrust_tools::processing::curves::{self, Curves};
use apertrust_tools::processing::dynamic_range::{self, DynamicRange};
use apertrust_tools::processing::tone_equalizer::{self, ToneEqualizer};
use apertrust_tools::{ProcessingDefinition, ProcessingTool, testing};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme, theme};
use egui::accesskit::Role;
use egui::{Key, Modifiers, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// The Luma curve's plot, less the inset that keeps its points inside it, and where a
/// value pair lies on it.
fn plot(harness: &Harness<'_, Panel>) -> egui::Rect {
    harness
        .get_by_role_and_label(Role::ListBox, "Curves, Luma")
        .rect()
        .shrink(Theme::default().spacing.s)
}

fn on(plot: egui::Rect, x: f32, y: f32) -> egui::Pos2 {
    pos2(
        plot.left() + x * plot.width(),
        plot.bottom() - y * plot.height(),
    )
}

/// The points a change sets on the Luma curve, and whether it ends its gesture.
fn luma_set(change: &Change) -> (&[[f32; 2]], bool) {
    match change {
        Change::Set {
            tool: "curves",
            control: curves::LUMA,
            value: ControlValue::Points(points),
            done,
        } => (points, *done),
        other => panic!("not the Luma curve's points: {other:?}"),
    }
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
}

#[test]
fn pressing_on_the_curve_adds_a_point_and_dragging_moves_it() {
    let mut harness = panel(&Curves, untouched(&Curves));
    harness.run();
    let plot = plot(&harness);
    // A press away from the diagonal adds a point there, between the ends.
    let (from, to) = (on(plot, 0.25, 0.45), on(plot, 0.3, 0.6));
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(to);
    harness.run();
    harness.drop_at(to);
    harness.run();
    let changes = &harness.state().changes;
    // The control holds every point, the ends among them.
    let (added, done) = luma_set(&changes[0]);
    assert!(done, "adding is a step of its own");
    assert_eq!(added.len(), 3);
    assert_eq!([added[0], added[2]], curves::CORNERS);
    assert!(near(added[1], [0.25, 0.45]), "{added:?}");
    // Dragging it on, the same press, moves the new point; its release ends the step.
    let (moved, done) = luma_set(changes.last().unwrap());
    assert!(done);
    assert!(near(moved[1], [0.3, 0.6]), "{moved:?}");
    assert!(changes[1..changes.len() - 1].iter().all(|c| !luma_set(c).1));
    // Screen readers hear the points, the ends among them.
    harness.get_by(|node| {
        node.role() == Role::ListBoxOption
            && node
                .label()
                .is_some_and(|label| label.starts_with("Point 3:"))
    });
}

/// The reading of Curves' Area whose pick marked `low` to `high`, `mean` their average,
/// on the curve `curve`, and chose its point at `point`.
fn curves_reading(curve: &'static str, [low, mean, high]: [f32; 3], point: f32) -> PickerReading {
    let stats = Stats {
        mean: [mean; 4],
        min: [low; 4],
        max: [high; 4],
    };
    PickerReading {
        through: 3,
        mode: CURVES_AREA,
        region: Region::Area([0.2, 0.2, 0.4, 0.4]),
        tool: Some(ToolReading {
            input: Some(stats),
            output: None,
            picked: Some(Shown {
                curve: Some(CurveMark {
                    curve,
                    low,
                    mean,
                    high,
                    point,
                }),
                ..Shown::default()
            }),
        }),
        frame: None,
    }
}

const CURVES_AREA: PhotoModeRef = PhotoModeRef::Tool {
    tool: "curves",
    mode: curves::AREA,
};

/// A pick chooses the point it chose on its tab's curve while its picker is on, taking no
/// focus, which stays on the photo for the picker's keys; once the plot has focus, ↑ moves
/// that point. A pick of another tab's curve chooses nothing on this one.
#[test]
fn a_pick_chooses_its_point_without_taking_the_focus() {
    let mut state = untouched(&Curves);
    let points = vec![[0.0, 0.0], [0.25, 0.3], [0.5, 0.5], [1.0, 1.0]];
    set(
        &mut state,
        curves::LUMA,
        ControlValue::Points(points),
        Some(Mark::Kept),
    );
    let mut harness = panel(&Curves, state);
    harness.state_mut().on = Some(CURVES_AREA);
    let focused =
        |harness: &Harness<'_, Panel>| harness.query_by(|node| node.is_focused()).is_some();
    let other = curves_reading(curves::RGB, [0.1, 0.25, 0.4], 0.25);
    harness.state_mut().picked.apply(Some(&other));
    harness.run();
    assert!(!focused(&harness));
    let luma = curves_reading(curves::LUMA, [0.3, 0.5, 0.7], 0.5);
    harness.state_mut().picked.apply(Some(&luma));
    harness.run();
    assert!(!focused(&harness));
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert!(harness.state().changes.is_empty());
    harness
        .get_by_role_and_label(Role::ListBox, "Curves, Luma")
        .focus();
    harness.run();
    // The plot focused, screen readers are on the chosen point, its active descendant.
    let point = harness
        .query_by(|node| node.is_focused())
        .and_then(|node| node.accesskit_node().label().map(|label| label.to_string()))
        .unwrap_or_default();
    assert!(point.starts_with("Point 3:"), "{point}");
    harness.key_press(Key::ArrowUp);
    harness.run();
    let (moved, done) = luma_set(harness.state().changes.last().unwrap());
    assert!(done);
    assert_eq!(moved[2][0], 0.5);
    assert!(moved[2][1] > 0.5, "{moved:?}");
}

/// A new pick that chooses the point an earlier one chose chooses it again, over a point
/// the keys chose since.
#[test]
fn a_new_pick_of_the_same_point_chooses_it_again() {
    let mut state = untouched(&Curves);
    let points = vec![[0.0, 0.0], [0.25, 0.3], [0.5, 0.5], [1.0, 1.0]];
    set(
        &mut state,
        curves::LUMA,
        ControlValue::Points(points),
        Some(Mark::Kept),
    );
    let mut harness = panel(&Curves, state);
    harness.state_mut().on = Some(CURVES_AREA);
    let chosen = |harness: &Harness<'_, Panel>| {
        harness
            .query_by(|node| node.is_focused())
            .and_then(|node| node.accesskit_node().label().map(|label| label.to_string()))
            .unwrap_or_default()
    };
    let first = curves_reading(curves::LUMA, [0.3, 0.5, 0.7], 0.5);
    harness.state_mut().picked.apply(Some(&first));
    harness.run();
    harness
        .get_by_role_and_label(Role::ListBox, "Curves, Luma")
        .focus();
    harness.run();
    assert!(
        chosen(&harness).starts_with("Point 3:"),
        "{}",
        chosen(&harness)
    );
    harness.key_press(Key::PageUp);
    harness.run();
    assert!(
        chosen(&harness).starts_with("Point 2:"),
        "{}",
        chosen(&harness)
    );
    // Another box, its average near the same point: that point chosen again.
    let second = curves_reading(curves::LUMA, [0.4, 0.51, 0.6], 0.5);
    harness.state_mut().picked.apply(Some(&second));
    harness.run();
    assert!(
        chosen(&harness).starts_with("Point 3:"),
        "{}",
        chosen(&harness)
    );
}

/// The readout under the curve: a dash with no point at hand, the point under the pointer
/// while it is over one, and the one a pick chose once it is not, in percent to a tenth.
#[test]
fn the_readout_shows_the_point_under_the_pointer_or_the_one_chosen() {
    let mut state = untouched(&Curves);
    let points = vec![[0.0, 0.0], [0.25, 0.3], [0.5, 0.5], [1.0, 1.0]];
    set(
        &mut state,
        curves::LUMA,
        ControlValue::Points(points),
        Some(Mark::Kept),
    );
    let mut harness = panel(&Curves, state);
    // Tall enough for the line under the curve.
    harness.set_size(egui::vec2(400.0, 560.0));
    harness.state_mut().on = Some(CURVES_AREA);
    harness.run();
    let shows = |harness: &Harness<'_, Panel>, input: &str, output: &str| {
        harness.query_by_label(input).is_some() && harness.query_by_label(output).is_some()
    };
    assert!(shows(&harness, "Input –", "Output –"));
    let plot = plot(&harness);
    harness.hover_at(on(plot, 0.25, 0.3));
    harness.run();
    assert!(shows(&harness, "Input 25.0%", "Output 30.0%"));
    let luma = curves_reading(curves::LUMA, [0.3, 0.5, 0.7], 0.5);
    harness.state_mut().picked.apply(Some(&luma));
    harness.hover_at(pos2(1.0, 1.0));
    harness.run();
    assert!(shows(&harness, "Input 50.0%", "Output 50.0%"));
}

#[test]
fn an_end_moves_like_any_point() {
    let mut state = untouched(&Curves);
    // High on the plot, inside the panel's window.
    let inside = ControlValue::Points(vec![[0.1, 0.7], [0.9, 0.8]]);
    set(&mut state, curves::LUMA, inside, Some(Mark::Kept));
    let mut harness = panel(&Curves, state);
    harness.run();
    let plot = plot(&harness);
    let (from, to) = (on(plot, 0.1, 0.7), on(plot, 0.2, 0.75));
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(to);
    harness.run();
    harness.drop_at(to);
    harness.run();
    let (moved, done) = luma_set(harness.state().changes.last().unwrap());
    assert!(done);
    assert_eq!(moved.len(), 2);
    assert!(near(moved[0], [0.2, 0.75]), "{moved:?}");
}

#[test]
fn delete_on_an_end_puts_it_back_at_its_corner() {
    let mut state = untouched(&Curves);
    let moved = ControlValue::Points(vec![[0.1, 0.2], [0.5, 0.6], [0.9, 0.8]]);
    set(&mut state, curves::LUMA, moved, Some(Mark::Kept));
    let mut harness = panel(&Curves, state);
    harness.run();
    harness
        .get_by_role_and_label(Role::ListBox, "Curves, Luma")
        .focus();
    harness.run();
    for key in [Key::Home, Key::Delete, Key::End, Key::Delete] {
        harness.key_press(key);
        harness.run();
    }
    let changes = &harness.state().changes;
    assert_eq!(changes.len(), 2, "{changes:?}");
    assert_eq!(
        luma_set(&changes[0]).0,
        [[0.0, 0.0], [0.5, 0.6], [0.9, 0.8]]
    );
    // The panel draws each change as it sends it, so the second keeps the first.
    assert_eq!(
        luma_set(&changes[1]).0,
        [[0.0, 0.0], [0.5, 0.6], [1.0, 1.0]]
    );
}

#[test]
fn a_point_on_the_straight_curve_keeps_it_straight() {
    let mut harness = panel(&Curves, untouched(&Curves));
    harness.run();
    harness
        .get_by_role_and_label(Role::ListBox, "Curves, Luma")
        .focus();
    harness.run();
    // Insert adds a point midway, on the curve drawn: the diagonal itself.
    harness.key_press(Key::Insert);
    harness.run();
    let (added, _) = luma_set(&harness.state().changes[0]);
    assert_eq!(added.len(), 3);
    assert!(curves::straight(added), "{added:?}");
}

#[test]
fn resetting_the_curve_straightens_it() {
    let mut state = untouched(&Curves);
    let bent = ControlValue::Points(vec![[0.0, 0.0], [0.25, 0.35], [1.0, 1.0]]);
    set(&mut state, curves::LUMA, bent.clone(), Some(Mark::Kept));
    let mut harness = panel(&Curves, state);
    harness.run();
    harness
        .get_by_role_and_label(Role::ListBox, "Curves, Luma")
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Delete);
    harness.run();
    let reset = Change::Reset {
        tool: "curves",
        control: curves::LUMA,
    };
    assert_eq!(harness.state().changes, std::slice::from_ref(&reset));
    assert_eq!(
        control(&harness.state().state, curves::LUMA).unwrap().value,
        ControlValue::Points(curves::CORNERS.to_vec())
    );
    // The header's reset resets the tool, the curve with it.
    set(
        &mut harness.state_mut().state,
        curves::LUMA,
        bent,
        Some(Mark::Kept),
    );
    harness.state_mut().changes.clear();
    harness.run();
    harness.get_by_label("Reset Curves").click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ResetTool { tool: "curves" }]
    );
}

/// Turns the bands to their graph, with the switch.
fn show_the_graph(harness: &mut Harness<'_, Panel>) {
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Graph")
        .click();
    harness.run();
    harness.run();
}

/// The tone equalizer's section open, its bands shown as a graph, its bands at
/// `bands`, and the graph's frame, less the room its nodes take round it.
fn graphed(bands: [f32; 9]) -> (Harness<'static, Panel>, egui::Rect) {
    let mut state = untouched(&ToneEqualizer);
    for (band, value) in tone_equalizer::BANDS.iter().zip(bands) {
        if value != 0.0 {
            set(
                &mut state,
                band,
                ControlValue::Number(value),
                Some(Mark::Kept),
            );
            // A band set turns the switched tool on, as the session reports it.
            (state.enabled, state.edited) = (true, true);
        }
    }
    let mut harness = panel(&ToneEqualizer, state);
    harness.run();
    show_the_graph(&mut harness);
    harness.state_mut().changes.clear();
    let graph = harness
        .get_by_role_and_label(Role::Group, GRAPH)
        .rect()
        .shrink(7.0);
    (harness, graph)
}

/// The bands' values the changes set, by band, and whether each set ended its gesture.
fn bands_set(changes: &[Change]) -> Vec<(&'static str, f32, bool)> {
    changes
        .iter()
        .map(|change| match change {
            Change::Set {
                tool: "tone_equalizer",
                control,
                value: ControlValue::Number(value),
                done,
            } => (*control, *value, *done),
            other => panic!("not a band's value: {other:?}"),
        })
        .collect()
}

#[test]
fn dragging_the_tone_equalizer_s_graph_moves_the_bands_as_darktable_s_does() {
    let (mut harness, graph) = graphed([0.0; 9]);
    // From the −4 EV node up a quarter of the graph, 1 EV: at darktable's default
    // smoothing each band rises by e^(−d²/2) of it, d its distance in EV, then, as
    // darktable's do, settles on the curve those bands give, its correction at each
    // node, rounded to the two decimals its slider shows: 0.96 where the falloff gives
    // 1, 0.65 for 0.61, 0.09 for 0.14, 0.04 for 0.01, and the ends, 0.0003, −0.01,
    // where darktable's projection, restated in f64, gives −0.0098.
    let from = pos2(graph.center().x, graph.center().y);
    let to = pos2(from.x, from.y - graph.height() / 4.0);
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.step();
    let falloff = [
        ("ev_minus_8", -0.01),
        ("ev_minus_7", 0.04),
        ("ev_minus_6", 0.09),
        ("ev_minus_5", 0.65),
        ("ev_minus_4", 0.96),
        ("ev_minus_3", 0.65),
        ("ev_minus_2", 0.09),
        ("ev_minus_1", 0.04),
        ("ev_0", -0.01),
    ];
    let moved = |done| -> Vec<(&str, f32, bool)> {
        falloff
            .iter()
            .map(|&(band, value)| (band, value, done))
            .collect()
    };
    // Every change while it moves, then once more on release, the bands' releases sent
    // as one step, which takes in the drag (decision 31).
    let changes = &harness.state().changes;
    assert_eq!(bands_set(&changes[..9]), moved(false));
    let [Change::Step(released)] = &changes[9..] else {
        panic!("the release as one step: {changes:?}");
    };
    assert_eq!(bands_set(released), moved(true));
    // The mirror shows them at once, the band's slider for screen readers as well.
    let shown = control(&harness.state().state, "ev_minus_4").unwrap();
    assert_eq!(shown.value, ControlValue::Number(0.96));
    let node = harness.get_by_role_and_label(Role::Slider, "−4 EV, mid-tones");
    assert_eq!(
        node.accesskit_node().numeric_value(),
        Some(f64::from(0.96f32))
    );
}

#[test]
fn a_double_click_on_the_tone_equalizer_s_graph_resets_its_bands() {
    let (mut harness, _) = graphed([0.5, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.25]);
    // Half a second on, so the tab's click makes no double-click; then two clicks.
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..2 {
        harness.get_by_role_and_label(Role::Group, GRAPH).click();
        harness.step();
    }
    harness.step();
    assert_eq!(harness.state().changes, [bands_reset()]);
    let values: Vec<ControlValue> = tone_equalizer::BANDS
        .iter()
        .map(|band| control(&harness.state().state, band).unwrap().value.clone())
        .collect();
    assert_eq!(values, vec![ControlValue::Number(0.0); 9]);
}

#[test]
fn the_tone_equalizer_s_graph_moves_and_resets_a_band_from_the_keys() {
    let (mut harness, _) = graphed([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5]);
    harness.get_by_role_and_label(Role::Group, GRAPH).focus();
    harness.run();
    // End chooses +0 EV; a step up is its slider's, 0.01 EV, ten with Shift.
    harness.key_press(Key::End);
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowUp);
    harness.run();
    // Ctrl's tenth of a step, 0.001 EV, is finer than the two decimals the band's row
    // shows, so it moves by the last of them, as a slider row's does.
    harness.key_press_modifiers(Modifiers::CTRL | Modifiers::COMMAND, Key::ArrowDown);
    harness.run();
    assert_eq!(
        bands_set(&harness.state().changes),
        [
            ("ev_0", 0.51, true),
            ("ev_0", 0.61, true),
            ("ev_0", 0.6, true)
        ]
    );
    // Delete resets it, Shift+Delete every band.
    harness.state_mut().changes.clear();
    harness.key_press(Key::Delete);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Delete);
    harness.run();
    let changes = &harness.state().changes;
    let reset = Change::Reset {
        tool: "tone_equalizer",
        control: "ev_0",
    };
    assert_eq!(changes, &[reset, bands_reset()]);
}

/// The nine bands' reset, as one step.
fn bands_reset() -> Change {
    let resets = tone_equalizer::BANDS.iter().map(|&control| Change::Reset {
        tool: "tone_equalizer",
        control,
    });
    Change::Step(resets.collect())
}

/// The Tone equalizer, its curve or the curve's width panicking, as a tool's code may.
struct Shaky {
    curve: bool,
    width: bool,
}

impl ProcessingTool for Shaky {
    fn definition(&self) -> &'static ProcessingDefinition {
        ToneEqualizer.definition()
    }

    fn owns(&self) -> &'static [apertrust_tools::Owned] {
        ToneEqualizer.owns()
    }

    fn bind(
        &self,
        values: &apertrust_tools::ToolValues,
        image: &ImageContext,
        base: &apertrust_tools::Base,
    ) -> Vec<apertrust_tools::Setting> {
        ToneEqualizer.bind(values, image, base)
    }

    fn curve(&self, control: &str, values: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        assert!(!self.curve, "the curve panics");
        ToneEqualizer.curve(control, values)
    }

    fn curve_width(&self, control: &str, values: &Controls) -> Option<f32> {
        assert!(!self.width, "the width panics");
        ToneEqualizer.curve_width(control, values)
    }
}

static CURVE_PANICS: Shaky = Shaky {
    curve: true,
    width: false,
};

static WIDTH_PANICS: Shaky = Shaky {
    curve: false,
    width: true,
};

/// At its defaults the band graph draws the curve the operation renders, darktable's
/// ripple of up to 0.025 EV, whether the tool is on or off.
#[test]
fn the_band_graph_at_the_defaults_is_the_ripple() {
    let values = ToneEqualizer.definition().defaults();
    let first = tone_equalizer::BANDS[0];
    let drawn = equalizer_curve(&ToneEqualizer, first, &values, -8.0)
        .unwrap()
        .unwrap();
    let highest = drawn.iter().copied().fold(f32::MIN, f32::max);
    assert!((highest - 0.0253).abs() < 1e-3, "{highest}");
}

#[test]
fn a_graph_whose_tool_panics_draws_no_curve_and_moves_nothing() {
    for tool in [&CURVE_PANICS, &WIDTH_PANICS] {
        let mut state = untouched(tool);
        (state.enabled, state.edited) = (true, true);
        let mut harness = panel(tool, state);
        harness.run();
        show_the_graph(&mut harness);
        harness.state_mut().changes.clear();
        let graph = harness
            .get_by_role_and_label(Role::Group, GRAPH)
            .rect()
            .shrink(7.0);
        let from = graph.center();
        let to = pos2(from.x, from.y - graph.height() / 4.0);
        harness.hover_at(from);
        harness.step();
        harness.drag_at(from);
        harness.step();
        harness.hover_at(to);
        harness.step();
        harness.drop_at(to);
        harness.step();
        assert!(
            harness.state().changes.is_empty(),
            "{:?}",
            harness.state().changes
        );
    }
}

#[test]
fn the_tone_equalizer_s_graph_is_disabled_on_a_photo_open_for_viewing_only() {
    let mut state = untouched(&ToneEqualizer);
    for shown in &mut state.controls {
        shown.available = false;
    }
    let mut harness = panel(&ToneEqualizer, state);
    harness.run();
    show_the_graph(&mut harness);
    harness.state_mut().changes.clear();
    let graph = harness.get_by_role_and_label(Role::Group, GRAPH);
    assert!(graph.accesskit_node().is_disabled());
    let rect = graph.rect();
    harness.hover_at(rect.center());
    harness.step();
    harness.drag_at(rect.center());
    harness.step();
    harness.hover_at(rect.center_top());
    harness.step();
    harness.drop_at(rect.center_top());
    harness.step();
    assert!(
        harness
            .state()
            .changes
            .iter()
            .all(|change| matches!(change, Change::Tab { .. })),
        "{:?}",
        harness.state().changes
    );
}

/// The mask's reading as the session sends it, the zones' 5th and 95th percentiles at
/// `percentiles`.
fn mask_reading(percentiles: [f32; 2]) -> ReadoutReading {
    ReadoutReading {
        tool: "tone_equalizer".to_owned(),
        readout: tone_equalizer::MASK_HISTOGRAM.to_owned(),
        through: 1,
        value: Some(ReadoutValue::Histogram(Histogram {
            range: [-8.0, 0.0],
            channels: vec![vec![10; 256]],
            pixels: 2560,
            percentiles: [(0.05, percentiles[0]), (0.95, percentiles[1])]
                .map(|(share, value)| Percentile { share, value })
                .to_vec(),
        })),
        too_large: false,
    }
}

/// What screen readers hear of the widget named `name`.
fn description(harness: &Harness<'_, Panel>, name: &str) -> String {
    let node = harness.get_by_label(name);
    node.accesskit_node().description().unwrap_or_default()
}

/// The band graph draws the zones' histogram the session measured behind the bands, with
/// darktable's warning where the zones overflow them, which screen readers hear.
#[test]
fn the_tone_equalizer_s_graph_draws_the_zones_histogram_with_its_warnings() {
    let (mut harness, _) = graphed([0.0; 9]);
    let said = description(&harness, GRAPH);
    assert!(!said.starts_with("The photo's"), "{said}");
    (harness.state_mut().readouts).receive(mask_reading([-8.0, -1.0]));
    harness.run();
    let said = description(&harness, GRAPH);
    assert!(
        said.starts_with("The photo's shadows go past the −8 EV band"),
        "{said}"
    );
}

/// The Zones group draws the same reading alone, a strip under its header's Fit zones and
/// over Zone shift, with its warnings.
#[test]
fn the_zones_group_draws_the_zones_histogram_alone() {
    const STRIP: &str = "Tone equalizer, zones' histogram";
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    (harness.state_mut().readouts).receive(mask_reading([-6.0, -0.05]));
    harness.state_mut().groups.insert("zones", true);
    harness.run();
    harness.run();
    let top = |name: &str| harness.get_by_label(name).rect().top();
    assert!(top("Fit zones") < top(STRIP));
    assert!(top(STRIP) < top("Zone shift"));
    let said = description(&harness, STRIP);
    assert!(
        said.starts_with("The photo's highlights go past the +0 EV band"),
        "{said}"
    );
}

/// The graph draws the zones' histogram behind the bands, so the Zones group's strip shows
/// only while the bands are sliders: Show as Graph takes it away, Sliders brings it back.
#[test]
fn the_zones_group_draws_its_strip_in_the_sliders_view_only() {
    const STRIP: &str = "Tone equalizer, zones' histogram";
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    harness.state_mut().groups.insert("zones", true);
    harness.run();
    harness.run();
    assert!(harness.query_by_label(STRIP).is_some(), "sliders");
    show_the_graph(&mut harness);
    assert!(harness.query_by_label(STRIP).is_none(), "graph");
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Sliders")
        .click();
    harness.run();
    harness.run();
    assert!(harness.query_by_label(STRIP).is_some(), "sliders again");
}

/// Whether the frame drawn last fills a histogram inside `area`, in the graphs' histogram
/// colour.
fn histogram_inside(harness: &Harness<'_, Panel>, area: egui::Rect) -> bool {
    let colour = theme(&harness.ctx).colors.graph_histogram;
    harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Mesh(mesh)
            if !mesh.vertices.is_empty()
                && mesh.vertices.iter().all(|v| v.color == colour)
                && area.expand(0.5).contains_rect(mesh.calc_bounds()))
    })
}

/// AgX's strip draws the histogram of what its curve reads behind the curve once the
/// session has measured it, and the strip alone before.
#[test]
fn agx_s_strip_draws_the_photo_s_light_behind_its_curve() {
    const STRIP: &str = "Dynamic range, graph of the tone curve";
    let mut harness = panel(&DynamicRange, untouched(&DynamicRange));
    harness.run();
    let strip = harness.get_by_label(STRIP).rect();
    assert!(!histogram_inside(&harness, strip), "no reading yet");
    let bins: Vec<u32> = (0..256).map(|k| 10 + k % 7).collect();
    (harness.state_mut().readouts).receive(ReadoutReading {
        tool: "dynamic_range".to_owned(),
        readout: dynamic_range::INPUT_HISTOGRAM.to_owned(),
        through: 1,
        value: Some(ReadoutValue::Histogram(Histogram {
            range: [0.5 / 256.0, 255.5 / 256.0],
            channels: vec![bins],
            pixels: 900,
            percentiles: Vec::new(),
        })),
        too_large: false,
    });
    harness.run();
    let strip = harness.get_by_label(STRIP).rect();
    assert!(histogram_inside(&harness, strip));
}

/// Sigmoid's strip draws the histogram of what its curve reads behind the curve once the
/// session has measured it, and the strip alone before, AgX's reading never.
#[test]
fn sigmoid_s_strip_draws_the_photo_s_light_behind_its_curve() {
    const STRIP: &str = "Dynamic range, graph of the tone curve";
    let mut state = untouched(&DynamicRange);
    let sigmoid = dynamic_range::METHODS.iter().position(|m| *m == "sigmoid");
    let method = ControlValue::Choice(sigmoid.unwrap() as u32);
    set(&mut state, dynamic_range::METHOD, method, None);
    let mut harness = panel(&DynamicRange, state);
    harness.run();
    let reading = |readout: &str| ReadoutReading {
        tool: "dynamic_range".to_owned(),
        readout: readout.to_owned(),
        through: 1,
        value: Some(ReadoutValue::Histogram(Histogram {
            range: [0.5 / 256.0, 255.5 / 256.0],
            channels: vec![(0..256).map(|k| 10 + k % 7).collect()],
            pixels: 900,
            percentiles: Vec::new(),
        })),
        too_large: false,
    };
    (harness.state_mut().readouts).receive(reading(dynamic_range::INPUT_HISTOGRAM));
    harness.run();
    let strip = harness.get_by_label(STRIP).rect();
    assert!(!histogram_inside(&harness, strip), "AgX's reading");
    let readout = dynamic_range::SIGMOID_INPUT_HISTOGRAM;
    (harness.state_mut().readouts).receive(reading(readout));
    harness.run();
    let strip = harness.get_by_label(STRIP).rect();
    assert!(histogram_inside(&harness, strip));
}

/// Fit zones, the wand on the Zones group's header, runs once the zones' reading has come,
/// the group open or closed: drawn disabled before it, and pressed it asks the session to
/// work Zone shift and Zone spread out from it (decision 107), the group staying as it was.
#[test]
fn fit_zones_runs_once_the_zones_reading_has_come() {
    for open in [false, true] {
        let mut state = untouched(&ToneEqualizer);
        state.enabled = true;
        let mut harness = panel(&ToneEqualizer, state);
        // Tall enough for the whole page, the group's header at its foot.
        harness.set_size(egui::vec2(400.0, 900.0));
        harness.state_mut().groups.insert("zones", open);
        harness.run();
        harness.run();
        let button = harness.get_by_role_and_label(Role::Button, "Fit zones");
        assert!(button.accesskit_node().is_disabled(), "open {open}");
        (harness.state_mut().readouts).receive(mask_reading([-6.0, -1.0]));
        harness.run();
        harness.state_mut().changes.clear();
        harness
            .get_by_role_and_label(Role::Button, "Fit zones")
            .click();
        harness.run();
        assert_eq!(
            harness.state().changes,
            [Change::Compute {
                tool: "tone_equalizer",
                compute: "fit_zones",
            }],
            "open {open}"
        );
    }
}

/// Fit zones is drawn disabled while the tool is off, though a reading has come, since the
/// session plans no zones' reading then and refuses the compute (decision 107).
#[test]
fn fit_zones_is_disabled_while_the_tool_is_off() {
    let mut harness = panel(&ToneEqualizer, untouched(&ToneEqualizer));
    // Tall enough for the whole page, the group's header at its foot.
    harness.set_size(egui::vec2(400.0, 900.0));
    (harness.state_mut().readouts).receive(mask_reading([-6.0, -1.0]));
    harness.run();
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, "Fit zones");
    assert!(button.accesskit_node().is_disabled());
    harness.state_mut().state.enabled = true;
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, "Fit zones");
    assert!(!button.accesskit_node().is_disabled());
}

/// The Tone equalizer's panel with the Zones group open at a size that holds the page, the
/// tool on and, with `reading`, the zones' reading in.
fn zones_open(state: ToolState, reading: bool) -> Harness<'static, Panel> {
    let mut harness = panel(&ToneEqualizer, state);
    harness.set_size(egui::vec2(400.0, 900.0));
    harness.state_mut().groups.insert("zones", true);
    if reading {
        (harness.state_mut().readouts).receive(mask_reading([-6.0, -1.0]));
    }
    harness.run();
    harness.run();
    harness
}

/// A state of the Tone equalizer, on, with Preserve details set to `filter`.
fn equalizing(filter: &str) -> ToolState {
    let mut state = untouched(&ToneEqualizer);
    state.enabled = true;
    let option = tone_equalizer::FILTERS.iter().position(|f| *f == filter);
    let details = ControlValue::Choice(option.unwrap() as u32);
    set(&mut state, tone_equalizer::PRESERVE_DETAILS, details, None);
    state
}

/// Zone shift's wand and Zone spread's, on their rows with the Zones group open, each asks
/// the session for its own compute once the zones' reading has come, Fit zone shift and Fit
/// zone spread, never Fit zones' (decision 107).
#[test]
fn each_zone_slider_s_wand_asks_for_its_own_compute() {
    for (wand, compute) in [
        ("Fit zone shift", "fit_zone_shift"),
        ("Fit zone spread", "fit_zone_spread"),
    ] {
        let mut harness = zones_open(equalizing("full"), false);
        // Drawn disabled before the reading has come.
        let button = harness.get_by_role_and_label(Role::Button, wand);
        assert!(button.accesskit_node().is_disabled(), "{wand}");
        (harness.state_mut().readouts).receive(mask_reading([-6.0, -1.0]));
        harness.run();
        harness.state_mut().changes.clear();
        harness.get_by_role_and_label(Role::Button, wand).click();
        harness.run();
        assert_eq!(
            harness.state().changes,
            [Change::Compute {
                tool: "tone_equalizer",
                compute,
            }],
            "{wand}"
        );
    }
}

/// Each wand sits on its slider's row, on the label's line at the value's end, under the
/// previous row, and Fit zones stays on the header above them.
#[test]
fn the_zone_wands_sit_on_their_sliders_rows() {
    let harness = zones_open(equalizing("full"), true);
    let rect = |label: &str| harness.get_by_label(label).rect();
    let wand = |label: &str| harness.get_by_role_and_label(Role::Button, label).rect();
    let mut above = wand("Fit zones").bottom();
    for (slider, button) in [
        ("Zone shift", "Fit zone shift"),
        ("Zone spread", "Fit zone spread"),
    ] {
        let (row, wand) = (rect(slider), wand(button));
        let y = wand.center().y;
        assert!(
            above < y && y < row.top(),
            "{button} above {slider}'s track"
        );
        assert!(wand.left() > row.center().x, "{button} at the row's end");
        above = row.bottom();
    }
}

/// The slider wands are drawn disabled while the tool is off, though a reading has come,
/// as Fit zones is (decision 107).
#[test]
fn the_zone_slider_wands_are_disabled_while_the_tool_is_off() {
    let mut harness = zones_open(untouched(&ToneEqualizer), true);
    for wand in ["Fit zone shift", "Fit zone spread"] {
        let button = harness.get_by_role_and_label(Role::Button, wand);
        assert!(button.accesskit_node().is_disabled(), "{wand}");
    }
    harness.state_mut().state.enabled = true;
    harness.run();
    for wand in ["Fit zone shift", "Fit zone spread"] {
        let button = harness.get_by_role_and_label(Role::Button, wand);
        assert!(!button.accesskit_node().is_disabled(), "{wand}");
    }
}

/// Zone spread's wand goes with its row, only where Preserve details is a Full option;
/// Zone shift's is there whatever it holds.
#[test]
fn zone_spread_s_wand_is_only_where_its_row_is() {
    for (filter, spread) in [
        ("off", false),
        ("half", false),
        ("half_guided", false),
        ("full", true),
        ("full_guided", true),
    ] {
        let harness = zones_open(equalizing(filter), true);
        let drawn = |wand: &str| {
            harness
                .query_by_role_and_label(Role::Button, wand)
                .is_some()
        };
        assert!(drawn("Fit zone shift"), "{filter}");
        assert_eq!(drawn("Fit zone spread"), spread, "{filter}");
        assert!(drawn("Fit zones"), "{filter}");
    }
}

/// The open Zones group with its zones' histogram, Fit zones on its header and a wand on
/// Zone shift's row and on Zone spread's.
#[test]
fn the_zones_group_draws_a_wand_on_each_zone_slider() {
    let mut harness = zones_open(equalizing("full"), true);
    harness.snapshot("tone-equalizer-zones-wands");
}

/// Curves' section with a curve drawn, on Luma with Area's pick marked on it and its point
/// chosen, and on RGB with its Options open, in every theme and the pseudo-locale, as wide
/// as the Tools panel at its narrowest, where its five tabs are tightest.
fn photograph_curves(which: Builtin, locale: Locale, name: &str) {
    let mut luma = untouched(&Curves);
    set(
        &mut luma,
        curves::LUMA,
        ControlValue::Points(vec![
            [0.0, 0.0],
            [0.17, 0.11],
            [0.5, 0.5],
            [0.83, 0.89],
            [1.0, 1.0],
        ]),
        Some(Mark::Kept),
    );
    // A switched tool, on once its curve moved, as the session reports it (decision 32).
    (luma.enabled, luma.off) = (true, false);
    let mut panels = [Panels::default(), Panels::default()];
    panels[1].apply(&Change::Tab {
        tool: "curves",
        tab: 1,
    });
    let states = [luma.clone(), luma];
    let mut picked = crate::pickers::Picked::new();
    picked.apply(Some(&curves_reading(curves::LUMA, [0.32, 0.5, 0.71], 0.5)));
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 930.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::builtin(which));
            apertrust_ui::set_locale(ctx, locale);
        })
        .build_ui(move |ui| {
            let panel = theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, (state, panels)) in states.iter().zip(&panels).enumerate() {
                let groups = move |_: &str| i == 1;
                ui.push_id(i, |ui| {
                    section(
                        ui,
                        registry(),
                        &Curves,
                        state,
                        Head {
                            open: true,
                            ..Head::default()
                        },
                        panels,
                        &groups,
                        apertrust_ui::components::ShownAs::Sliders,
                        true,
                        None,
                        &Pickers {
                            drawn: &["curves"],
                            on: Some(CURVES_AREA),
                            picked: &picked,
                            ..Pickers::NONE
                        },
                        &crate::readouts::Readouts::default(),
                        apertrust_ui::components::Scale::Linear,
                        &ImageContext::full(8, 8),
                        None,
                    )
                });
            }
        });
    harness.run();
    harness.snapshot(name);
}

#[test]
fn curves_in_the_dark_theme() {
    photograph_curves(Builtin::Dark, Locale::EnGb, "curves-dark");
}

#[test]
fn curves_in_the_grey_theme() {
    photograph_curves(Builtin::Grey, Locale::EnGb, "curves-grey");
}

#[test]
fn curves_in_the_light_theme() {
    photograph_curves(Builtin::Light, Locale::EnGb, "curves-light");
}

#[test]
fn curves_in_the_high_contrast_theme() {
    photograph_curves(Builtin::HighContrast, Locale::EnGb, "curves-high-contrast");
}

#[test]
fn curves_in_the_pseudo_locale() {
    photograph_curves(Builtin::Dark, Locale::Pseudo, "curves-pseudo");
}

const CURVE: &str = "Colour equalizer, curve";

/// The Colour equalizer's section open on `tab`, its controls as `set` says, and its
/// graph's frame.
fn colour_equalizer(
    tool: &'static dyn ProcessingTool,
    tab: &str,
    set_to: &[(&str, f32)],
) -> (Harness<'static, Panel>, egui::Rect) {
    let mut state = untouched(tool);
    for &(control, value) in set_to {
        set(
            &mut state,
            control,
            ControlValue::Number(value),
            Some(Mark::Kept),
        );
        // A control set turns the switched tool on, as the session reports it.
        (state.enabled, state.edited) = (true, true);
    }
    let mut harness = panel(tool, state);
    // Its tabs open in the graph, as the tool's definition says.
    harness.state_mut().shown = apertrust_ui::components::ShownAs::Graph;
    harness.run();
    if tab != "Hue" {
        harness.get_by_role_and_label(Role::Tab, tab).click();
        harness.run();
    }
    harness.run();
    // Half a second on, so no earlier click makes a double-click.
    for _ in 0..30 {
        harness.step();
    }
    harness.state_mut().changes.clear();
    let graph = harness.get_by_role_and_label(Role::Group, CURVE).rect();
    (harness, graph)
}

/// Where node `k` lies on `graph` at `value` of its range, `low` to `high`, with Node
/// placement `shift` in degrees.
fn on_graph(
    graph: egui::Rect,
    k: usize,
    shift: f32,
    value: f32,
    [low, high]: [f32; 2],
) -> egui::Pos2 {
    pos2(
        graph.left() + (k as f32 / 8.0 + shift / 360.0) * graph.width(),
        graph.top() + (high - value) / (high - low) * graph.height(),
    )
}

/// A press at `from` and a drag to `to`.
fn drag_from(harness: &mut Harness<'static, Panel>, from: egui::Pos2, to: egui::Pos2) {
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.step();
}

/// Two clicks at `at`, a double-click.
fn double_click_at(harness: &mut Harness<'static, Panel>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.step();
    for _ in 0..2 {
        harness.drag_at(at);
        harness.step();
        harness.drop_at(at);
        harness.step();
    }
    harness.step();
}

/// The values the changes set, by control, and whether each set ended its gesture.
fn nodes_set(changes: &[Change]) -> Vec<(&'static str, f32, bool)> {
    changes
        .iter()
        .map(|change| match change {
            Change::Set {
                tool: "colour_equalizer",
                control,
                value: ControlValue::Number(value),
                done,
            } => (*control, *value, *done),
            other => panic!("not a node's value: {other:?}"),
        })
        .collect()
}

#[test]
fn the_colour_equalizer_draws_its_graph_on_each_tab() {
    let set = [
        ("green_hue", 40.0),
        ("blue_hue", -30.0),
        ("orange_saturation", 50.0),
        ("cyan_saturation", -60.0),
        ("yellow_lightness", 30.0),
        ("magenta_lightness", -40.0),
    ];
    let mut results = egui_kittest::SnapshotResults::new();
    for (tab, snapshot, name) in [
        ("Hue", "colour-equalizer-hue", "Red hue"),
        (
            "Saturation",
            "colour-equalizer-saturation",
            "Red saturation",
        ),
        ("Lightness", "colour-equalizer-lightness", "Red lightness"),
    ] {
        let (mut harness, _) = colour_equalizer(&ColourEqualizer, tab, &set);
        // Each node a slider named by its node's full name, in the graph, its only row.
        let red = harness
            .get_all_by_role_and_label(Role::Slider, name)
            .count();
        assert_eq!(red, 1, "{name}");
        harness.snapshot(snapshot);
        results.extend_harness(&mut harness);
    }
}

#[test]
fn dragging_a_node_of_the_colour_equalizer_s_graph_sets_it() {
    let (mut harness, graph) = colour_equalizer(&ColourEqualizer, "Hue", &[]);
    // Green from its ground up a quarter of the graph: 90° of the 360° it spans.
    let from = on_graph(graph, 3, 0.0, 0.0, [-180.0, 180.0]);
    let to = on_graph(graph, 3, 0.0, 90.0, [-180.0, 180.0]);
    drag_from(&mut harness, from, to);
    let set = nodes_set(&harness.state().changes);
    assert!(
        set.iter().all(|&(control, ..)| control == "green_hue"),
        "{set:?}"
    );
    let &(_, value, done) = set.last().unwrap();
    assert!(done && (value - 90.0).abs() < 1.0, "{set:?}");
    assert!(set[..set.len() - 1].iter().all(|&(.., done)| !done));
    let shown = control(&harness.state().state, "green_hue").unwrap();
    assert_eq!(shown.value, ControlValue::Number(value));
}

#[test]
fn a_press_off_every_node_of_the_colour_equalizer_s_graph_moves_nothing() {
    let (mut harness, graph) = colour_equalizer(&ColourEqualizer, "Saturation", &[]);
    // Over green, a quarter of the graph above it.
    let from = on_graph(graph, 3, 0.0, 50.0, [-100.0, 100.0]);
    let to = on_graph(graph, 3, 0.0, 80.0, [-100.0, 100.0]);
    drag_from(&mut harness, from, to);
    assert!(
        harness.state().changes.is_empty(),
        "{:?}",
        harness.state().changes
    );
}

#[test]
fn a_double_click_on_the_colour_equalizer_s_graph_resets_a_node_or_all() {
    let set = [("red_lightness", 20.0), ("blue_lightness", -40.0)];
    let (mut harness, graph) = colour_equalizer(&ColourEqualizer, "Lightness", &set);
    let range = [-100.0, 100.0];
    double_click_at(&mut harness, on_graph(graph, 5, 0.0, -40.0, range));
    assert_eq!(
        harness.state().changes,
        [Change::Reset {
            tool: "colour_equalizer",
            control: "blue_lightness"
        }]
    );
    for _ in 0..30 {
        harness.step();
    }
    harness.state_mut().changes.clear();
    // Off every node, every node of the tab, as one step.
    double_click_at(&mut harness, on_graph(graph, 2, 0.0, 80.0, range));
    let resets = LIGHTNESSES.iter().map(|&control| Change::Reset {
        tool: "colour_equalizer",
        control,
    });
    assert_eq!(harness.state().changes, [Change::Step(resets.collect())]);
}

const LIGHTNESSES: [&str; 8] = [
    "red_lightness",
    "orange_lightness",
    "yellow_lightness",
    "green_lightness",
    "cyan_lightness",
    "blue_lightness",
    "purple_lightness",
    "magenta_lightness",
];

#[test]
fn the_colour_equalizer_s_graph_moves_and_resets_a_node_from_the_keys() {
    let (mut harness, _) = colour_equalizer(&ColourEqualizer, "Hue", &[]);
    harness.get_by_role_and_label(Role::Group, CURVE).focus();
    harness.run();
    // End chooses magenta; a step up is its slider's, 1°, ten with Shift.
    harness.key_press(Key::End);
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowUp);
    harness.run();
    assert_eq!(
        nodes_set(&harness.state().changes),
        [("magenta_hue", 1.0, true), ("magenta_hue", 11.0, true)]
    );
    harness.state_mut().changes.clear();
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Reset {
            tool: "colour_equalizer",
            control: "magenta_hue"
        }]
    );
}

#[test]
fn range_shift_moves_the_colour_equalizer_s_nodes_along_the_hue() {
    let (mut harness, graph) = colour_equalizer(&ColourEqualizer, "Hue", &[("range_shift", 22.5)]);
    // Red a sixteenth of the graph in, where it would be off the graph's start.
    let range = [-180.0, 180.0];
    let from = on_graph(graph, 0, 22.5, 0.0, range);
    let to = on_graph(graph, 0, 22.5, -45.0, range);
    drag_from(&mut harness, from, to);
    let set = nodes_set(&harness.state().changes);
    let &(control, value, done) = set.last().unwrap();
    assert!(
        control == "red_hue" && done && (value + 45.0).abs() < 1.0,
        "{set:?}"
    );
}

/// The Colour equalizer, its curve panicking, as a tool's code may.
struct ShakyColour;

impl ProcessingTool for ShakyColour {
    fn definition(&self) -> &'static ProcessingDefinition {
        ColourEqualizer.definition()
    }

    fn owns(&self) -> &'static [apertrust_tools::Owned] {
        ColourEqualizer.owns()
    }

    fn bind(
        &self,
        values: &apertrust_tools::ToolValues,
        image: &ImageContext,
        base: &apertrust_tools::Base,
    ) -> Vec<apertrust_tools::Setting> {
        ColourEqualizer.bind(values, image, base)
    }

    fn curve(&self, _: &str, _: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        panic!("the curve panics")
    }
}

#[test]
fn a_hue_curve_whose_tool_panics_draws_no_curve_and_moves_nothing() {
    let (mut harness, graph) = colour_equalizer(&ShakyColour, "Hue", &[("red_hue", 10.0)]);
    let range = [-180.0, 180.0];
    let from = on_graph(graph, 3, 0.0, 0.0, range);
    drag_from(&mut harness, from, on_graph(graph, 3, 0.0, 90.0, range));
    assert!(
        harness.state().changes.is_empty(),
        "{:?}",
        harness.state().changes
    );
}

const TONAL_RANGES: &str = "Colour balance, graph of the tonal ranges";

/// The curves painted inside the graph named `name`, in the order they are painted: each
/// one's points.
fn curves_in(harness: &Harness<'_, Panel>, name: &str) -> Vec<Vec<egui::Pos2>> {
    let graph = harness.get_by_label(name).rect().expand(1.0);
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Path(path) if graph.contains_rect(path.visual_bounding_rect()) => {
                Some(path.points.clone())
            }
            _ => None,
        })
        .collect()
}

/// Colour balance's Tonal ranges group, once opened, draws darktable's graph of the three
/// zones' weights, from the values shown: a fall-off's change pending redraws the curves
/// it weighs at once, the shadows' and the mid-tones', and leaves the highlights' as they
/// were. At the defaults the shadows fall across the graph and the highlights rise.
#[test]
fn colour_balance_s_tonal_ranges_graph_follows_a_fall_off_pending() {
    let tool: &'static dyn ProcessingTool = &ColourBalance;
    let mut harness = panel(tool, untouched(tool));
    harness.set_size(egui::vec2(400.0, 1000.0));
    harness.run();
    harness.state_mut().groups.insert("tonal_ranges", true);
    harness.run();
    harness.run();
    let top = |name: &str| harness.get_by_label(name).rect().top();
    assert!(top(TONAL_RANGES) < top("Shadows fall-off"));
    let before = curves_in(&harness, TONAL_RANGES);
    assert_eq!(before.len(), 3, "{before:?}");
    let [shadows, _, highlights] = &before[..] else {
        unreachable!()
    };
    // y grows downwards: the shadows' weight is high at black and low at white.
    assert!(shadows[0].y < shadows.last().unwrap().y);
    assert!(highlights[0].y > highlights.last().unwrap().y);

    Pending::Control {
        tool: "colour_balance",
        control: "shadows_fall_off",
        value: ControlValue::Number(300.0),
    }
    .show(tool, &mut harness.state_mut().state, &testing::image());
    harness.run();
    let after = curves_in(&harness, TONAL_RANGES);
    assert_eq!(after.len(), 3, "{after:?}");
    assert_ne!(after[0], before[0]);
    assert_ne!(after[1], before[1]);
    assert_eq!(after[2], before[2]);
}
