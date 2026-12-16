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

//! Grid by dragging the Browser's edge (decision 37; `docs/gui.md`, Grid): across the
//! Viewer turns it on, back from the far side turns it off, End on the edge turns it on, and
//! none of it writes the Browser's size.

use apertrust_ui::Mode;
use apertrust_ui::components::ToolsPanelPosition;

use super::benches::{photo_room, quick_bench};
use super::*;

const FOLDER: &str = "/photos";
/// How many photos the folder holds: enough to fill Grid's room and scroll it.
const PHOTOS: usize = 150;

/// The bench on Linux, `FOLDER` open in the Browser at `position`, the Tools panel at the
/// right, with the settings changed by `with`.
fn browsing(
    position: BrowserPosition,
    size: egui::Vec2,
    with: impl FnOnce(&mut Settings),
) -> Harness<'static, Bench> {
    let mut settings = Settings {
        browser: settings::BrowserSettings {
            position,
            ..settings::BrowserSettings::default()
        },
        panel_position: ToolsPanelPosition::Right,
        ..Settings::default()
    };
    with(&mut settings);
    let mut harness = quick_bench(OperatingSystem::Nix, &settings, size);
    let names: Vec<String> = (0..PHOTOS).map(|i| format!("p{i:03}.ARW")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    harness.state_mut().open_folder_at(FOLDER, &names);
    harness.run();
    harness
}

/// The edge's accessible name where the Browser is at `position`.
fn edge_name(position: BrowserPosition) -> &'static str {
    if position.is_column() {
        "Browser width"
    } else {
        "Browser height"
    }
}

/// The rows and columns the Browser keeps, as `settings.toml` would have them.
fn kept(harness: &Harness<'_, Bench>) -> (usize, usize) {
    let browser = harness.state().shell.browser;
    (browser.rows, browser.columns)
}

/// The Viewer's far side, `inside` points in from it, across the window's middle: the line
/// a drag of the edge goes along.
fn far_side(harness: &Harness<'_, Bench>, position: BrowserPosition, inside: f32) -> egui::Pos2 {
    let middle = harness.ctx.content_rect().center();
    match position {
        BrowserPosition::Bottom => egui::pos2(middle.x, toolbar(harness).bottom() + inside),
        BrowserPosition::Left => {
            // The grid's right margin, beside the scroll bar's lane, which is 8 wide.
            let edge = harness.get_by_role_and_label(Role::Splitter, "Tools panel width");
            egui::pos2(edge.rect().center().x - 8.0 - inside, middle.y)
        }
        BrowserPosition::Right => egui::pos2(inside, middle.y),
    }
}

/// Presses at `from`, moves the pointer through `via` and lets go at the last, each in a
/// frame of its own.
fn drag(harness: &mut Harness<'_, Bench>, from: egui::Pos2, via: &[egui::Pos2]) {
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    for at in via {
        harness.hover_at(*at);
        harness.run();
    }
    harness.drop_at(*via.last().expect("a place to let go at"));
    harness.run();
}

/// Drags the Browser's edge to `inside` points from the Viewer's far side, by way of the
/// middle, where the Browser has its most lines.
fn drag_across(harness: &mut Harness<'_, Bench>, position: BrowserPosition, inside: f32) {
    let from = harness
        .get_by_role_and_label(Role::Splitter, edge_name(position))
        .rect()
        .center();
    let to = far_side(harness, position, inside);
    drag(harness, from, &[from + (to - from) / 2.0, to]);
}

/// Decision 37: dragging the Browser's edge across the Viewer, past its least, turns Grid
/// on wherever the Browser is, and the drag writes no rows or columns, the ones it passed
/// on its way included; dragged back from the far side, Grid turns off and the Browser is
/// as it was, the photo at its size.
#[test]
fn dragging_the_browsers_edge_across_the_viewer_turns_grid_on_and_back_turns_it_off() {
    // Touch mode in a landscape window is the desktop's layout, its finger a pointer.
    for mode in [Mode::Standard, Mode::Touch] {
        for position in BrowserPosition::ALL {
            let case = format!("{mode:?}, {position:?}");
            let size = egui::vec2(1200.0, 700.0);
            let mut harness = browsing(position, size, |settings| settings.mode = mode);
            let (lines, room) = (kept(&harness), photo_room(&harness));
            drag_across(&mut harness, position, 12.0);
            assert!(harness.state().shell.grid.on, "{case}");
            assert_eq!(kept(&harness), lines, "{case}: the drag wrote the size");
            let ctx = egui::Context::default();
            let saved = harness.state().shell.to_settings(&ctx).browser;
            assert_eq!((saved.rows, saved.columns), lines, "{case}");

            // Back from the far side, past the line it was turned on at.
            let from = far_side(&harness, position, 4.0);
            let to = far_side(&harness, position, 300.0);
            drag(&mut harness, from, &[from + (to - from) / 2.0, to]);
            assert!(!harness.state().shell.grid.on, "{case}");
            assert_eq!(kept(&harness), lines, "{case}");
            assert_eq!(photo_room(&harness), room, "{case}");
        }
    }
}

/// A drag that stops short of the Viewer's far side only resizes: Grid stays off, and the
/// Browser keeps the lines the drag let go at. Back from the far side, a short drag leaves
/// Grid on.
#[test]
fn a_short_drag_of_the_edge_only_resizes_and_a_short_one_back_keeps_grid() {
    for position in BrowserPosition::ALL {
        let case = format!("{position:?}");
        let mut harness = browsing(position, egui::vec2(1600.0, 1000.0), |_| {});
        let before = kept(&harness);
        drag_across(&mut harness, position, 150.0);
        assert!(!harness.state().shell.grid.on, "{case}");
        assert_ne!(kept(&harness), before, "{case}: the drag resized");

        harness.state_mut().shell.set_grid(true);
        harness.run();
        let from = far_side(&harness, position, 4.0);
        let short = far_side(&harness, position, 20.0);
        drag(&mut harness, from, &[short]);
        assert!(harness.state().shell.grid.on, "{case}");
    }
}

/// End on the focused edge turns Grid on, as the drag does, and keeps the Browser's size.
#[test]
fn end_on_the_browsers_edge_turns_grid_on() {
    for position in BrowserPosition::ALL {
        let case = format!("{position:?}");
        let mut harness = browsing(position, egui::vec2(1200.0, 700.0), |_| {});
        let lines = kept(&harness);
        let name = edge_name(position);
        harness.get_by_role_and_label(Role::Splitter, name).focus();
        harness.run();
        harness.key_press(Key::End);
        harness.run();
        assert!(harness.state().shell.grid.on, "{case}");
        assert_eq!(kept(&harness), lines, "{case}");
    }
}

/// Touch mode, in a portrait window the bottom Browser's top edge, dragged across the photo
/// above it with a finger, turns Grid on, and back from its far side turns it off.
#[test]
fn touch_mode_s_bottom_browser_edge_turns_grid_on_and_back_turns_it_off() {
    let size = egui::vec2(800.0, 1200.0);
    let mut harness = browsing(BrowserPosition::Bottom, size, |settings| {
        settings.mode = Mode::Touch;
    });
    let lines = kept(&harness);
    let name = edge_name(BrowserPosition::Bottom);
    let from = harness
        .get_by_role_and_label(Role::Splitter, name)
        .rect()
        .center();
    let top = toolbar(&harness).bottom();
    let to = egui::pos2(from.x, top + 12.0);
    drag(&mut harness, from, &[from + (to - from) / 2.0, to]);
    assert!(harness.state().shell.grid.on);
    assert_eq!(kept(&harness), lines);
    let from = egui::pos2(from.x, top + 4.0);
    drag(&mut harness, from, &[egui::pos2(from.x, top + 400.0)]);
    assert!(!harness.state().shell.grid.on);
    assert_eq!(kept(&harness), lines);
}

/// What the Browser's far side lets through, with Grid on, at each place: the browser bar's
/// button nearest it, the cell nearest it and the scroll bar each do their own work, and
/// Grid stays on. The scroll bar's lane is at the Browser's right, which at the left is the
/// far side.
#[test]
fn the_far_side_leaves_the_bar_the_cells_and_the_scroll_bar_their_own_drags_and_clicks() {
    for position in BrowserPosition::ALL {
        let case = format!("{position:?}");
        let mut harness = browsing(position, egui::vec2(1200.0, 700.0), |_| {});
        harness.state_mut().shell.set_grid(true);
        harness.run();

        // The bar's button nearest the far side opens its menu: Zoom at the right end of
        // the bar at the left, Sort at the start of it elsewhere.
        let name = if position == BrowserPosition::Left {
            "Thumbnail size"
        } else {
            "Sort"
        };
        harness.get_by_role_and_label(Role::Button, name).click();
        harness.run();
        let opened = harness.query_all_by_role(Role::Menu).next().is_some();
        assert!(opened, "{case}: {name} opened no menu");
        harness.key_press(Key::Escape);
        harness.run();
        assert!(
            harness.state().shell.grid.on,
            "{case}: the menu's Esc left Grid"
        );

        // The cell nearest the far side, clicked at its edge on that side, is selected.
        let first = harness
            .get_by_role_and_label(Role::ListItem, "p000.ARW")
            .rect();
        let cells: Vec<egui::Rect> = (harness.query_all_by_role(Role::ListItem))
            .map(|cell| cell.rect())
            .filter(|cell| (cell.top() - first.top()).abs() <= 0.5)
            .collect();
        let at = match position {
            BrowserPosition::Left => {
                let last = cells.iter().max_by(|a, b| a.right().total_cmp(&b.right()));
                let last = last.expect("a cell");
                egui::pos2(last.right() - 2.0, last.center().y)
            }
            BrowserPosition::Right | BrowserPosition::Bottom => {
                let near = cells.iter().min_by(|a, b| a.left().total_cmp(&b.left()));
                let near = near.expect("a cell");
                egui::pos2(near.left() + 2.0, near.top() + 2.0)
            }
        };
        harness.state_mut().take_commands();
        harness.hover_at(at);
        harness.run();
        harness.drag_at(at);
        harness.drop_at(at);
        harness.run();
        let sent = harness.state_mut().take_commands();
        let selected = |command: &Command| matches!(command, Command::Selection(_));
        assert!(sent.iter().any(selected), "{case}: {sent:?}");
        assert!(harness.state().shell.grid.on, "{case}: the click left Grid");

        // A drag of the scroll bar's handle, in its lane at the Browser's right, scrolls
        // the cells and does not end Grid.
        let list = harness.get_by_role_and_label(Role::List, "Browser").rect();
        let before = harness
            .get_by_role_and_label(Role::ListItem, "p000.ARW")
            .rect();
        let lane = egui::pos2(list.right() - 4.0, first.top() + 20.0);
        drag(
            &mut harness,
            lane,
            &[lane + egui::vec2(0.0, 80.0), lane + egui::vec2(0.0, 160.0)],
        );
        assert!(
            harness.state().shell.grid.on,
            "{case}: the scroll bar's drag left Grid"
        );
        let after = harness.query_by_role_and_label(Role::ListItem, "p000.ARW");
        let moved = after.is_none_or(|cell| cell.rect().top() < before.top() - 20.0);
        assert!(moved, "{case}: the cells did not scroll");
    }
}
