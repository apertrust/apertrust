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

//! Levels' graph on the tool's page: the controls it sets, each tab's graph with its
//! three handles and no slider rows, and photographs of the page as the board draws it
//! (Simple tools · 10 · Levels).

use apertrust_engine::session::ToolState;
use apertrust_tools::processing::levels::{self, Levels};
use apertrust_ui::{Builtin, Theme};
use egui::accesskit::Role;
use egui::{Key, Modifiers, Pos2, Rect, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::mirror::pending::control;
use crate::testing::tool_panel::{Panel, THEMES, panel, set, untouched};
use crate::tool_panel::*;

/// Levels with `levels` set, the tool on as the session reports a switched tool a control
/// was written on.
fn levels_with(set_to: &[(&str, f32)]) -> Harness<'static, Panel> {
    let mut state: ToolState = untouched(&Levels);
    for &(id, value) in set_to {
        set(
            &mut state,
            id,
            ControlValue::Number(value),
            Some(Mark::Kept),
        );
        (state.enabled, state.off) = (true, false);
    }
    let mut harness = panel(&Levels, state);
    harness.set_size(egui::vec2(400.0, 272.0));
    harness.run();
    // Half a second on, so no earlier click makes a double-click.
    for _ in 0..30 {
        harness.step();
    }
    harness
}

/// The Luma tab's graph, with its handles.
const LUMA: &str = "Levels, Luma";

fn graph(harness: &Harness<'static, Panel>, name: &str) -> Rect {
    harness.get_by_role_and_label(Role::Group, name).rect()
}

/// Where the level `v` lies across the graph, halfway down its plot.
fn at(graph: Rect, v: f32) -> Pos2 {
    pos2(graph.left() + v * graph.width(), graph.top() + 48.0)
}

fn drag(harness: &mut Harness<'static, Panel>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.step();
    harness.step();
}

/// The value the mirror shows for `id`.
fn shown(harness: &Harness<'static, Panel>, id: &str) -> f32 {
    match control(&harness.state().state, id).map(|c| c.value.clone()) {
        Some(ControlValue::Number(value)) => value,
        other => panic!("{id}: {other:?}"),
    }
}

/// The values a change sets, by control, and whether each ends its gesture, in order: a
/// `Step` is its changes'.
fn sets(changes: &[Change]) -> Vec<(&'static str, f32, bool)> {
    let mut all = Vec::new();
    for change in changes {
        match change {
            Change::Set {
                tool: "levels",
                control,
                value: ControlValue::Number(value),
                done,
            } => all.push((*control, *value, *done)),
            Change::Step(inner) => all.extend(sets(inner)),
            other => panic!("not a level's value: {other:?}"),
        }
    }
    all
}

/// How many changes end a gesture: each is one step of the history.
fn steps(changes: &[Change]) -> usize {
    changes
        .iter()
        .filter(|change| match change {
            Change::Set { done, .. } => *done,
            Change::Step(_) | Change::Reset { .. } => true,
            _ => false,
        })
        .count()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// Each tab draws darktable's graph with its three handles, named by the control's full
/// name, and no slider row: the handles are the controls.
#[test]
fn each_tab_draws_its_graph_with_three_handles_and_no_slider_rows() {
    let mut harness = levels_with(&[]);
    for tab in ["Luma", "Red", "Green", "Blue"] {
        if tab != "Luma" {
            harness.get_by_role_and_label(Role::Tab, tab).click();
            harness.run();
        }
        let name = format!("Levels, {tab}");
        harness.get_by_role_and_label(Role::Group, &name);
        let sliders: Vec<String> = harness
            .get_all_by_role(Role::Slider)
            .filter_map(|node| node.accesskit_node().label())
            .collect();
        let expected: Vec<String> = ["black", "grey", "white"]
            .iter()
            .map(|level| format!("{tab} {level}"))
            .collect();
        assert_eq!(sliders, expected, "{tab}");
    }
}

/// The handles show what the mirror holds: a tab's levels in percent.
#[test]
fn the_handles_show_the_levels_the_mirror_holds() {
    let harness = levels_with(&[("red_black", 0.1), ("red_grey", 0.4), ("red_white", 0.9)]);
    harness.get_by_role_and_label(Role::Tab, "Red").click();
    let mut harness = harness;
    harness.run();
    for (name, percent) in [("Red black", 10.0), ("Red grey", 40.0), ("Red white", 90.0)] {
        let node = harness.get_by_role_and_label(Role::Slider, name);
        assert_eq!(node.accesskit_node().data().numeric_value(), Some(percent));
    }
}

/// A drag of grey sets it alone, each change but the last not done, the last done: one step.
#[test]
fn dragging_grey_sets_it_alone_and_the_release_is_one_step() {
    let mut harness = levels_with(&[]);
    let graph = graph(&harness, LUMA);
    drag(&mut harness, at(graph, 0.5), at(graph, 0.3));
    let changes = &harness.state().changes;
    let sets = sets(changes);
    assert!(
        sets.iter().all(|&(control, ..)| control == "luma_grey"),
        "{sets:?}"
    );
    let (&(_, value, done), moving) = sets.split_last().unwrap();
    assert!(done && near(value, 0.3), "{sets:?}");
    assert!(moving.iter().all(|&(.., done)| !done), "{sets:?}");
    assert_eq!(steps(changes), 1);
    assert!(near(shown(&harness, "luma_grey"), 0.3));
}

/// Black dragged on keeps grey's place between black and white as it was when the drag
/// began, as darktable's handle does: black 0.2, grey 0.3 and white 0.6 start a quarter of
/// the way, and black at 0.3 has grey at 0.375. Every step of the drag moves them together,
/// and the release is one step of both.
#[test]
fn dragging_black_carries_grey_with_it_as_one_step() {
    let mut harness = levels_with(&[("luma_black", 0.2), ("luma_grey", 0.3), ("luma_white", 0.6)]);
    let graph = graph(&harness, LUMA);
    drag(&mut harness, at(graph, 0.2), at(graph, 0.3));
    let changes = &harness.state().changes;
    let sets = sets(changes);
    let (black, grey) = (shown(&harness, "luma_black"), shown(&harness, "luma_grey"));
    assert!(near(black, 0.3), "{black}");
    assert!(
        near(grey, black + 0.25 * (0.6 - black)),
        "{grey} with black at {black}"
    );
    assert_eq!(shown(&harness, "luma_white"), 0.6);
    // Grey is set with black on every change, and on the release both, one step.
    assert!(
        sets.iter()
            .all(|&(control, ..)| matches!(control, "luma_black" | "luma_grey")),
        "{sets:?}"
    );
    let Some(Change::Step(released)) = changes.last() else {
        panic!("the release as one step: {changes:?}");
    };
    assert_eq!(
        released
            .iter()
            .map(|change| sets_of(change))
            .collect::<Vec<_>>(),
        [("luma_black", true), ("luma_grey", true)]
    );
    assert_eq!(steps(changes), 1);
}

fn sets_of(change: &Change) -> (&'static str, bool) {
    let &(control, _, done) = sets(std::slice::from_ref(change)).first().unwrap();
    (control, done)
}

/// A handle dragged to where grey would come within a twentieth of another stops there, as
/// darktable's minimum gaps do: grey at 0.05 from black, black and white 0.1 apart through
/// grey's share.
#[test]
fn a_handle_stops_where_the_gaps_would_break() {
    let mut harness = levels_with(&[("luma_black", 0.2), ("luma_grey", 0.3), ("luma_white", 0.6)]);
    let graph = graph(&harness, LUMA);
    // Black dragged to the far end stops where grey, a quarter of the way, would come within
    // a twentieth of white.
    drag(&mut harness, at(graph, 0.2), at(graph, 0.95));
    let [black, grey, white] =
        ["luma_black", "luma_grey", "luma_white"].map(|id| shown(&harness, id));
    assert!(
        near(black, 0.4) && near(grey, 0.45) && near(white, 0.6),
        "{black} {grey} {white}"
    );
    assert!(white - grey >= levels::GAP - 1e-4 && grey - black >= levels::GAP - 1e-4);
    // Grey alone is held a twentieth from black.
    drag(&mut harness, at(graph, 0.45), at(graph, 0.0));
    let grey = shown(&harness, "luma_grey");
    assert!(near(grey, black + levels::GAP), "{grey}");
}

/// ← and → nudge the chosen handle by 0.02, Shift ten times as far; a key press is one step
/// of its own, and black's takes grey with it.
#[test]
fn the_arrow_keys_nudge_the_chosen_handle_one_step_a_press() {
    let mut harness = levels_with(&[("luma_black", 0.2), ("luma_grey", 0.3), ("luma_white", 0.6)]);
    harness
        .get_by_role_and_label(Role::Slider, "Luma white")
        .focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert!(near(shown(&harness, "luma_white"), 0.62));
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    harness.run();
    assert!(near(shown(&harness, "luma_white"), 0.42));
    let presses = harness.state().changes.len();
    assert_eq!(steps(&harness.state().changes), presses);
    assert_eq!(presses, 2);
    // Black's nudge sets grey with it, as one step.
    harness.state_mut().changes.clear();
    harness
        .get_by_role_and_label(Role::Slider, "Luma black")
        .focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    let changes = &harness.state().changes;
    assert_eq!(steps(changes), 1, "{changes:?}");
    let sets = sets(changes);
    assert_eq!(
        sets.iter()
            .map(|&(control, ..)| control)
            .collect::<Vec<_>>(),
        ["luma_black", "luma_grey"]
    );
    assert!(near(shown(&harness, "luma_black"), 0.22));
    assert!(near(
        shown(&harness, "luma_grey"),
        0.22 + 0.25 * (0.42 - 0.22)
    ));
}

/// A double-click on the graph puts the tab's three levels back, one step; the other tabs'
/// stay.
#[test]
fn a_double_click_puts_the_tab_s_levels_back_as_one_step() {
    let mut harness = levels_with(&[
        ("luma_black", 0.2),
        ("luma_grey", 0.3),
        ("luma_white", 0.6),
        ("blue_white", 0.8),
    ]);
    let graph = graph(&harness, LUMA);
    let target = at(graph, 0.4);
    harness.hover_at(target);
    harness.step();
    for _ in 0..2 {
        harness.drag_at(target);
        harness.step();
        harness.drop_at(target);
        harness.step();
    }
    harness.step();
    let reset = |control| Change::Reset {
        tool: "levels",
        control,
    };
    assert_eq!(
        harness.state().changes,
        [Change::Step(vec![
            reset("luma_black"),
            reset("luma_grey"),
            reset("luma_white"),
        ])]
    );
    assert_eq!(
        ["luma_black", "luma_grey", "luma_white", "blue_white"].map(|id| shown(&harness, id)),
        [0.0, 0.5, 1.0, 0.8]
    );
}

/// The page of the tab `tab` in `theme`, its levels as `set_to` says, the handle `chosen`
/// focused.
fn photograph(
    theme: Builtin,
    tab: &str,
    set_to: &[(&str, f32)],
    chosen: Option<&str>,
    name: &str,
) -> egui_kittest::SnapshotResult {
    let mut harness = levels_with(set_to);
    apertrust_ui::install(&harness.ctx, Theme::builtin(theme));
    if tab != "Luma" {
        harness.get_by_role_and_label(Role::Tab, tab).click();
    }
    harness.run();
    if let Some(chosen) = chosen {
        harness.get_by_role_and_label(Role::Slider, chosen).focus();
        harness.run();
    }
    harness.remove_cursor();
    harness.run();
    harness.try_snapshot(name)
}

/// The page as the board draws it (Simple tools · 10 · Levels), in each theme: 1, Luma
/// stretched, black raised and white lowered, the tab with its dot; 2, grey dragged left,
/// its value at the graph's top right; 4, Red's white chosen on the Red tab, Luma's dot
/// beside Red's.
#[test]
fn the_page_as_the_board_draws_it() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, name) in THEMES {
        results.add(photograph(
            theme,
            "Luma",
            &[("luma_black", 0.12), ("luma_white", 0.86)],
            None,
            &format!("levels-luma-{name}"),
        ));
        results.add(photograph(
            theme,
            "Luma",
            &[
                ("luma_black", 0.12),
                ("luma_grey", 0.3),
                ("luma_white", 0.86),
            ],
            Some("Luma grey"),
            &format!("levels-grey-{name}"),
        ));
        results.add(photograph(
            theme,
            "Red",
            &[
                ("luma_black", 0.12),
                ("luma_white", 0.86),
                ("red_white", 0.86),
            ],
            Some("Red white"),
            &format!("levels-red-{name}"),
        ));
    }
}

mod pickers;
