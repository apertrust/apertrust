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

//! Levels' graph through the app's frame (decision 150, `docs/tools/levels.md`): a drag of
//! a handle sends the controls it sets as `SetControl` gestures, one of which ends it, and
//! black or white takes grey with it, in the same step; the arrow keys nudge the chosen
//! handle and each press is a change of its own; the Luma tab holds the graph at first.

use super::*;

const LEVELS: &str = "levels";

/// Levels shown on its Luma tab, the tool on with black at 0.2, grey at 0.3 and white at
/// 0.6.
fn on_luma() -> Harness<'static, Bench> {
    let mut harness = revealed(LEVELS, |values| {
        for (control, level) in [("luma_black", 0.2), ("luma_grey", 0.3), ("luma_white", 0.6)] {
            set_in(values, LEVELS, control, ControlValue::Number(level));
        }
    });
    // Half a second on, so no earlier click makes a double-click.
    for _ in 0..30 {
        harness.step();
    }
    harness
}

/// Luma's graph, its box.
fn graph(harness: &Harness<'_, Bench>) -> egui::Rect {
    harness
        .get_by_role_and_label(Role::Group, "Levels, Luma")
        .rect()
}

fn at(graph: egui::Rect, v: f32) -> egui::Pos2 {
    egui::pos2(graph.left() + v * graph.width(), graph.top() + 48.0)
}

fn drag(harness: &mut Harness<'_, Bench>, from: egui::Pos2, to: egui::Pos2) {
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

/// The levels' commands the app sent, each with its value and whether it ends a gesture, and
/// how many commands complete a change (one step of the history each).
struct Sent {
    sets: Vec<(String, f32, bool)>,
    steps: usize,
}

fn sent_levels(harness: &mut Harness<'_, Bench>) -> Sent {
    fn collect(command: &Command, sets: &mut Vec<(String, f32, bool)>) {
        match command {
            Command::SetControl {
                tool,
                control,
                value: ControlValue::Number(value),
                done,
            } if tool == LEVELS => sets.push((control.clone(), *value, *done)),
            Command::Step { commands, .. } => {
                commands.iter().for_each(|inner| collect(inner, sets));
            }
            other => panic!("not a level's value: {other:?}"),
        }
    }
    let commands = harness.state_mut().take_commands();
    let mut sets = Vec::new();
    for command in &commands {
        collect(command, &mut sets);
    }
    Sent {
        steps: commands.iter().filter(|command| completes(command)).count(),
        sets,
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// The page draws the graph on Luma, its three handles the controls: sliders named by the
/// full names, and no other slider.
#[test]
fn the_page_is_the_graph_and_its_handles() {
    let harness = on_luma();
    graph(&harness);
    let sliders: Vec<String> = harness
        .get_all_by_role(Role::Slider)
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert_eq!(sliders, ["Luma black", "Luma grey", "Luma white"]);
}

/// A drag of grey sends grey alone, as gestures, its release the one command that completes
/// a change: one step.
#[test]
fn a_drag_of_grey_is_one_step() {
    let mut harness = on_luma();
    let graph = graph(&harness);
    drag(&mut harness, at(graph, 0.3), at(graph, 0.45));
    let sent = sent_levels(&mut harness);
    assert!(
        sent.sets.iter().all(|(control, ..)| control == "luma_grey"),
        "{:?}",
        sent.sets
    );
    let (last, moving) = sent.sets.split_last().expect("changes");
    assert!(last.2 && near(last.1, 0.45), "{:?}", sent.sets);
    assert!(moving.iter().all(|set| !set.2), "{:?}", sent.sets);
    assert_eq!(sent.steps, 1);
}

/// A drag of black sends grey with it, in the proportion it had as the drag began, and its
/// release is one step of both.
#[test]
fn a_drag_of_black_moves_grey_in_proportion_in_one_step() {
    let mut harness = on_luma();
    let graph = graph(&harness);
    drag(&mut harness, at(graph, 0.2), at(graph, 0.3));
    let sent = sent_levels(&mut harness);
    let last = |control: &str| {
        sent.sets
            .iter()
            .rev()
            .find(|set| set.0 == control)
            .map(|set| set.1)
            .expect(control)
    };
    // Grey a quarter of the way from black to white.
    assert!(near(last("luma_black"), 0.3), "{:?}", sent.sets);
    assert!(
        near(last("luma_grey"), 0.3 + 0.25 * (0.6 - 0.3)),
        "{:?}",
        sent.sets
    );
    assert!(sent.sets.iter().all(|set| set.0 != "luma_white"));
    assert_eq!(sent.steps, 1);
    // The last two are the release, both done.
    let released = &sent.sets[sent.sets.len() - 2..];
    assert!(released.iter().all(|set| set.2), "{:?}", sent.sets);
}

/// → on the chosen handle nudges it by 0.02, Shift ten times as far, each press a change
/// that completes, white's with grey, which goes with it: the arrows are the handle's, not
/// the app's.
#[test]
fn the_arrow_keys_nudge_the_chosen_handle() {
    let mut harness = on_luma();
    harness
        .get_by_role_and_label(Role::Slider, "Luma white")
        .focus();
    harness.run();
    harness.state_mut().forget_sent();
    harness.key_press(Key::ArrowRight);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    harness.run();
    let sent = sent_levels(&mut harness);
    assert_eq!(
        sent.sets
            .iter()
            .map(|(control, _, done)| (control.as_str(), *done))
            .collect::<Vec<_>>(),
        [
            ("luma_white", true),
            ("luma_grey", true),
            ("luma_white", true),
            ("luma_grey", true)
        ]
    );
    let whites = [sent.sets[0].1, sent.sets[2].1];
    assert!(
        near(whites[0], 0.62) && near(whites[1], 0.42),
        "{:?}",
        sent.sets
    );
    assert_eq!(sent.steps, 2);
}
