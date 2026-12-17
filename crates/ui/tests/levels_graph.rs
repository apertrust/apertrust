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

//! Interaction tests for the levels graph, driven as a person or a screen reader would and
//! found through AccessKit (`docs/gui.md`, Testing), and photographs of it in each theme.

use apertrust_ui::components::{HistogramInk, LevelsAction, LevelsGraph, Scale};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme};
use egui::accesskit::{Action, ActionData, ActionRequest, Role};
use egui::{Event, Key, Modifiers, Pos2, Rect, Shape, pos2, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};

const NAME: &str = "Levels, Luma";
const LABELS: [&str; 3] = ["Black", "Grey", "White"];
const NAMES: [&str; 3] = ["Luma black", "Luma grey", "Luma white"];

/// The graph's levels and what it reported, applied as the app would: a handle goes where
/// it is asked, with no rule between the levels, so each test sees what the graph said.
struct Graph {
    levels: [f32; 3],
    enabled: bool,
    /// A histogram behind it, drawn with [`LevelsGraph::histogram`] where given: its bins,
    /// ink, scale and peak.
    histogram: Option<(Vec<f32>, HistogramInk, Scale, f32)>,
    actions: Vec<LevelsAction>,
}

impl Graph {
    fn apply(&mut self, action: LevelsAction) {
        match action {
            LevelsAction::Move { handle, to, .. } => self.levels[handle] = to,
            LevelsAction::Reset => self.levels = [0.0, 0.5, 1.0],
        }
        self.actions.push(action);
    }
}

fn graph_in(
    theme: Builtin,
    levels: [f32; 3],
    setup: impl FnOnce(&mut Graph),
) -> Harness<'static, Graph> {
    let mut state = Graph {
        levels,
        enabled: true,
        histogram: None,
        actions: Vec::new(),
    };
    setup(&mut state);
    let mut harness = harness()
        .with_size(vec2(320.0, 150.0))
        // Frames a sixtieth of a second apart, so two clicks make a double-click (0.3 s).
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| apertrust_ui::install(ctx, Theme::builtin(theme)))
        .build_ui_state(
            |ui, graph: &mut Graph| {
                ui.set_width(296.0);
                let mut drawn =
                    LevelsGraph::new(NAME, graph.levels, LABELS, NAMES).enabled(graph.enabled);
                if let Some((bins, ink, scale, peak)) = &graph.histogram {
                    drawn = drawn.histogram(bins, *ink, *scale, *peak);
                }
                let action = drawn.show(ui);
                if let Some(action) = action {
                    graph.apply(action);
                }
            },
            state,
        );
    harness.run();
    harness
}

fn graph(levels: [f32; 3]) -> Harness<'static, Graph> {
    graph_in(Builtin::Dark, levels, |_| {})
}

/// The graph's box, the plot and the strip of handles under it.
fn area(harness: &Harness<'_, Graph>) -> Rect {
    harness.get_by_role_and_label(Role::Group, NAME).rect()
}

/// Where the level `v` lies across the plot, at its middle.
fn at(area: Rect, v: f32) -> Pos2 {
    pos2(area.left() + v * area.width(), area.top() + 48.0)
}

/// Within a point of the plot, about 1/300 of it.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.005
}

fn drag(harness: &mut Harness<'_, Graph>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(to);
    harness.run();
    harness.drop_at(to);
    harness.run();
}

fn press(harness: &mut Harness<'_, Graph>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run();
}

fn focus(harness: &mut Harness<'_, Graph>, name: &str) {
    harness.get_by_role_and_label(Role::Slider, name).focus();
    harness.run();
}

/// What the screen reader hears of each handle: a slider of its full name, in percent.
#[test]
fn each_handle_is_a_named_slider_in_percent_under_the_group() {
    let harness = graph([0.1, 0.4, 0.9]);
    let group = harness.get_by_role_and_label(Role::Group, NAME);
    assert!(
        group
            .accesskit_node()
            .description()
            .is_some_and(|keys| keys.contains("arrow keys"))
    );
    for (name, percent) in NAMES.iter().zip([10.0, 40.0, 90.0]) {
        let node = harness.get_by_role_and_label(Role::Slider, name);
        let data = node.accesskit_node().data().clone();
        assert_eq!(data.numeric_value(), Some(percent), "{name}");
        assert_eq!(data.min_numeric_value(), Some(0.0));
        assert_eq!(data.max_numeric_value(), Some(100.0));
        for action in [Action::Increment, Action::Decrement, Action::SetValue] {
            assert!(data.supports_action(action), "{name}");
        }
    }
}

/// A press chooses the handle nearest to it, whatever the height, and the drag moves that
/// one alone to the pointer; every change is not done, and the release is.
#[test]
fn a_drag_moves_the_nearest_handle_to_the_pointer_and_ends_on_release() {
    let mut harness = graph([0.1, 0.5, 0.9]);
    let area = area(&harness);
    // Nearer grey than white, well off its line.
    drag(&mut harness, at(area, 0.62), at(area, 0.3));
    let actions = harness.state().actions.clone();
    let Some(LevelsAction::Move {
        handle,
        to,
        share,
        done,
    }) = actions.last().copied()
    else {
        panic!("{actions:?}");
    };
    assert_eq!((handle, done), (1, true), "{actions:?}");
    assert!(near(to, 0.3), "{to}");
    // Grey sat in the middle of black and white where the drag began.
    assert!((share - 0.5).abs() < 1e-6, "{share}");
    assert!(
        actions[..actions.len() - 1].iter().all(|a| matches!(
            a,
            LevelsAction::Move {
                handle: 1,
                done: false,
                ..
            }
        )),
        "{actions:?}"
    );
    assert_eq!(harness.state().levels[0], 0.1);
    assert_eq!(harness.state().levels[2], 0.9);
}

/// Where grey sat is where it sat as the drag began, not as it moves: black dragged on
/// reports the share its press found, though the caller moves grey with it.
#[test]
fn the_share_is_where_grey_sat_as_the_drag_began() {
    let mut harness = graph([0.2, 0.3, 0.6]);
    let area = area(&harness);
    let from = at(area, 0.2);
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    for v in [0.25, 0.3, 0.35] {
        harness.hover_at(at(area, v));
        harness.run();
        // The caller moves grey with black, as darktable keeps its place.
        let levels = &mut harness.state_mut().levels;
        levels[1] = levels[0] + 0.25 * (levels[2] - levels[0]);
    }
    harness.drop_at(at(area, 0.35));
    harness.run();
    let shares: Vec<f32> = harness
        .state()
        .actions
        .iter()
        .filter_map(|a| match a {
            LevelsAction::Move {
                handle: 0, share, ..
            } => Some(*share),
            _ => None,
        })
        .collect();
    assert!(!shares.is_empty());
    assert!(shares.iter().all(|s| (s - 0.25).abs() < 1e-6), "{shares:?}");
}

/// A press on a handle takes hold of it where the press is, so it never jumps to the
/// pointer; a press and release with no move report nothing.
#[test]
fn a_press_on_a_handle_holds_it_where_it_is() {
    let mut harness = graph([0.2, 0.5, 0.9]);
    let area = area(&harness);
    // Four points off grey's line: the handle stays where it is until the pointer moves.
    let off = at(area, 0.5) + vec2(4.0, 0.0);
    drag(&mut harness, off, off);
    assert!(
        harness.state().actions.is_empty(),
        "{:?}",
        harness.state().actions
    );
    drag(&mut harness, off, off + vec2(30.0, 0.0));
    let Some(LevelsAction::Move { to, .. }) = harness.state().actions.last().copied() else {
        panic!("{:?}", harness.state().actions);
    };
    assert!(near(to, 0.5 + 30.0 / area.width()), "{to}");
}

/// The pointer is held within the graph: a handle dragged past its end reaches 0 or 1.
#[test]
fn a_dragged_handle_stays_within_the_graph() {
    let mut harness = graph([0.1, 0.5, 0.9]);
    let area = area(&harness);
    drag(
        &mut harness,
        at(area, 0.9),
        pos2(area.right() + 40.0, area.top() + 48.0),
    );
    let Some(LevelsAction::Move { handle, to, .. }) = harness.state().actions.last().copied()
    else {
        panic!("{:?}", harness.state().actions);
    };
    assert_eq!((handle, to), (2, 1.0));
}

/// A press chooses the handle, which takes the focus, so the keys act on it.
#[test]
fn a_press_gives_the_focus_to_the_handle() {
    let mut harness = graph([0.1, 0.5, 0.9]);
    let area = area(&harness);
    drag(&mut harness, at(area, 0.5), at(area, 0.5));
    let focused = harness
        .get_by_role_and_label(Role::Slider, "Luma grey")
        .accesskit_node()
        .is_focused();
    assert!(focused);
    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    let Some(LevelsAction::Move {
        handle, to, done, ..
    }) = harness.state().actions.last().copied()
    else {
        panic!("{:?}", harness.state().actions);
    };
    assert_eq!((handle, done), (1, true));
    assert!(near(to, 0.52), "{to}");
}

/// ← and → move the focused handle by a step, Shift ten steps, Ctrl a tenth; each key is
/// done, so each is a step of the history.
#[test]
fn the_arrow_keys_nudge_the_focused_handle() {
    let mut harness = graph([0.1, 0.5, 0.9]);
    focus(&mut harness, "Luma white");
    for (modifiers, key, expected) in [
        (Modifiers::NONE, Key::ArrowLeft, 0.88),
        (Modifiers::SHIFT, Key::ArrowLeft, 0.68),
        (Modifiers::CTRL, Key::ArrowRight, 0.682),
        (Modifiers::SHIFT, Key::ArrowRight, 0.882),
    ] {
        press(&mut harness, modifiers, key);
        let Some(LevelsAction::Move {
            handle, to, done, ..
        }) = harness.state().actions.last().copied()
        else {
            panic!("{:?}", harness.state().actions);
        };
        assert_eq!((handle, done), (2, true), "{key:?}");
        assert!(
            (to - expected).abs() < 1e-4,
            "{key:?}: {to}, wanted {expected}"
        );
    }
    // The others stayed where they were.
    assert_eq!(harness.state().levels[..2], [0.1, 0.5]);
}

/// A nudge past an end stops at it, and the keys the app has the shortcuts for are left to
/// it: Alt with an arrow moves nothing.
#[test]
fn a_nudge_stops_at_the_end_and_the_app_s_modifiers_are_left_to_it() {
    let mut harness = graph([0.1, 0.5, 0.97]);
    focus(&mut harness, "Luma white");
    press(&mut harness, Modifiers::SHIFT, Key::ArrowRight);
    let Some(LevelsAction::Move { to, .. }) = harness.state().actions.last().copied() else {
        panic!("{:?}", harness.state().actions);
    };
    assert_eq!(to, 1.0);
    let before = harness.state().actions.len();
    press(&mut harness, Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(harness.state().actions.len(), before);
}

/// A screen reader steps a handle and sets it in percent.
#[test]
fn a_screen_reader_steps_and_sets_a_handle() {
    let mut harness = graph([0.1, 0.5, 0.9]);
    let (target_node, target_tree) = harness
        .get_by_role_and_label(Role::Slider, "Luma grey")
        .accesskit_node()
        .locate();
    let request = |action, data| {
        Event::AccessKitActionRequest(ActionRequest {
            action,
            target_node,
            target_tree,
            data,
        })
    };
    harness.event(request(Action::Increment, None));
    harness.run();
    let Some(LevelsAction::Move {
        handle, to, done, ..
    }) = harness.state().actions.last().copied()
    else {
        panic!("{:?}", harness.state().actions);
    };
    assert_eq!((handle, done), (1, true));
    assert!(near(to, 0.52), "{to}");
    harness.event(request(
        Action::SetValue,
        Some(ActionData::NumericValue(30.0)),
    ));
    harness.run();
    assert_eq!(harness.state().levels[1], 0.3);
}

/// A double-click puts the levels back, as darktable's does.
#[test]
fn a_double_click_resets_the_levels() {
    let mut harness = graph([0.1, 0.4, 0.8]);
    let area = area(&harness);
    for _ in 0..30 {
        harness.step();
    }
    let at = at(area, 0.4);
    harness.hover_at(at);
    harness.run();
    for _ in 0..2 {
        harness.drag_at(at);
        harness.step();
        harness.drop_at(at);
        harness.step();
    }
    harness.run();
    assert_eq!(harness.state().actions, [LevelsAction::Reset]);
    assert_eq!(harness.state().levels, [0.0, 0.5, 1.0]);
}

/// A disabled graph takes no press and no key.
#[test]
fn a_disabled_graph_takes_no_input() {
    let mut harness = graph_in(Builtin::Dark, [0.1, 0.5, 0.9], |graph| {
        graph.enabled = false
    });
    let area = area(&harness);
    drag(&mut harness, at(area, 0.5), at(area, 0.3));
    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    assert!(harness.state().actions.is_empty());
}

/// The text painted on the graph, which no screen reader finds: the chosen handle's value.
fn texts(harness: &Harness<'_, Graph>) -> Vec<String> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

/// The value stands at the graph's top right while a handle is dragged or has the focus,
/// in percent to a tenth, and not otherwise.
#[test]
fn the_chosen_handle_shows_its_value() {
    let mut harness = graph([0.1, 0.3, 0.9]);
    harness.remove_cursor();
    harness.run();
    assert!(texts(&harness).iter().all(|text| !text.contains('%')));
    focus(&mut harness, "Luma grey");
    assert!(texts(&harness).contains(&"Grey 30.0%".to_owned()));
    focus(&mut harness, "Luma white");
    assert!(texts(&harness).contains(&"White 90.0%".to_owned()));
}

/// A value that is not a number draws as the level's default and breaks nothing.
#[test]
fn a_level_that_is_not_a_number_is_drawn_at_its_default() {
    let harness = graph([f32::NAN, f32::INFINITY, 0.9]);
    let node = harness.get_by_role_and_label(Role::Slider, "Luma black");
    assert_eq!(node.accesskit_node().data().numeric_value(), Some(0.0));
}

/// The graph in each theme, as the board draws it: darktable's three levels with their
/// handles, and with the grey one chosen, edged in the accent, its value at the top right.
#[test]
fn the_graph_as_the_board_draws_it() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        let mut harness = graph_in(theme, [0.06, 0.3, 0.82], |_| {});
        harness.remove_cursor();
        harness.run();
        harness.snapshot(format!("levels-graph-{name}"));
        results.extend_harness(&mut harness);
        focus(&mut harness, "Luma grey");
        harness.remove_cursor();
        harness.run();
        harness.snapshot(format!("levels-graph-chosen-{name}"));
        results.extend_harness(&mut harness);
    }
}

/// 256 bins of a bell at `peak`, `width` wide, scaled by `height`, over a faint floor.
fn bell(peak: f32, width: f32, height: f32) -> Vec<f32> {
    (0..256)
        .map(|i| {
            let x = i as f32 / 255.0;
            height * (-((x - peak) / width).powi(2)).exp() + 0.03
        })
        .collect()
}

/// The histogram behind the graph, in each theme, as the board draws it: on Luma's tab
/// luminance in grey, on Red's red in the scopes' colour; the grid, the lines and the
/// handles stay over it.
#[test]
fn the_histogram_behind_the_graph() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        for (tab, ink) in [("luma", HistogramInk::Grey), ("red", HistogramInk::Red)] {
            let mut harness = graph_in(theme, [0.06, 0.3, 0.82], |graph| {
                graph.histogram = Some((bell(0.35, 0.16, 1.0), ink, Scale::Linear, 1.0));
            });
            harness.remove_cursor();
            harness.run();
            harness.snapshot(format!("levels-graph-histogram-{tab}-{name}"));
            results.extend_harness(&mut harness);
        }
    }
}

/// The meshes the graph drew with `histogram` behind it, those with any bar, and its
/// first line, by their place among its shapes.
fn histogram_drawn(
    histogram: Option<(Vec<f32>, HistogramInk, Scale, f32)>,
) -> (Vec<(usize, Rect)>, Option<usize>) {
    let mut harness = graph_in(Builtin::Dark, [0.06, 0.3, 0.82], |graph| {
        graph.histogram = histogram;
    });
    harness.run();
    let shapes = &harness.output().shapes;
    let meshes = (shapes.iter().enumerate())
        .filter_map(|(i, clipped)| match &clipped.shape {
            Shape::Mesh(mesh) if !mesh.vertices.is_empty() => Some((i, mesh.calc_bounds())),
            _ => None,
        })
        .collect();
    let line = (shapes.iter()).position(|c| matches!(c.shape, Shape::LineSegment { .. }));
    (meshes, line)
}

/// The histogram is drawn under the grid and the lines, and none where no bin counted
/// anything or the peak is 0.
#[test]
fn the_histogram_is_under_the_lines_and_none_when_empty() {
    let bell = bell(0.5, 0.2, 1.0);
    assert!(histogram_drawn(None).0.is_empty());
    let zeros = (vec![0.0; 256], HistogramInk::Grey, Scale::Linear, 1.0);
    assert!(histogram_drawn(Some(zeros)).0.is_empty());
    let no_peak = (bell.clone(), HistogramInk::Grey, Scale::Linear, 0.0);
    assert!(histogram_drawn(Some(no_peak)).0.is_empty());
    let (meshes, line) = histogram_drawn(Some((bell, HistogramInk::Red, Scale::Linear, 1.0)));
    let [(mesh, _)] = meshes[..] else {
        panic!("{meshes:?}");
    };
    assert!(line.is_some_and(|line| mesh < line), "{mesh} {line:?}");
}

/// The histogram's bars are as tall as the peak given says, on the scale given, the
/// Scopes' rule (`Scale::share`): a bin of the peak reaches the top, half of it half way
/// on the linear scale, more on the logarithmic.
#[test]
fn the_histogram_is_drawn_against_the_peak_and_scale_given() {
    let mut bins = vec![0.0; 256];
    bins[128] = 10.0;
    let height = |scale, peak| {
        let (meshes, _) = histogram_drawn(Some((bins.clone(), HistogramInk::Grey, scale, peak)));
        let [(_, bounds)] = meshes[..] else {
            panic!("{meshes:?}");
        };
        bounds.height()
    };
    let full = height(Scale::Linear, 10.0);
    assert!(full > 50.0, "{full}");
    assert!((height(Scale::Linear, 20.0) - full / 2.0).abs() < 0.01);
    let logarithmic = 11.0f32.ln() / 21.0f32.ln() * full;
    assert!((height(Scale::Logarithmic, 20.0) - logarithmic).abs() < 0.01);
    assert!(
        (height(Scale::Linear, 5.0) - full).abs() < 0.01,
        "cut at the top"
    );
}
