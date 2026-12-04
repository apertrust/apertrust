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

//! The Tools panel as a bottom sheet in Touch mode's portrait (decision 94; `docs/gui.md`,
//! Touch mode's layout): the photo and the Browser above it the window's width, its handle
//! and tab bar moving it between its three heights, its keys and F6, and the side panel in
//! landscape and in Standard.

use apertrust_ui::Mode;
use apertrust_ui::components::{BrowserPosition, SheetRest};

use super::*;

/// A portrait window, 800 × 1200 points, under a 64-point Toolbar: the sheet collapsed is
/// 100 high, its 44-point handle and its 56-point tab bar, half the window 600, and full
/// 1136.
const PORTRAIT: egui::Vec2 = egui::vec2(800.0, 1200.0);
const HANDLE: &str = "Tools panel height";
const EDGE: &str = "Tools panel width";

/// The bench in `mode`, `size` points large, on Windows, whose Toolbar starts with its menu
/// button.
fn window(mode: Mode, size: egui::Vec2) -> Harness<'static, Bench> {
    let settings = Settings {
        mode,
        ..Settings::default()
    };
    let mut harness = bench_in(OperatingSystem::Windows, &settings, size, 1.0);
    harness.run();
    harness
}

/// The sheet's handle, across its top.
fn handle(harness: &Harness<'_, Bench>) -> egui::Rect {
    harness.get_by_role_and_label(Role::Splitter, HANDLE).rect()
}

/// The sheet's height, from its handle's top to the window's foot, and where it rests.
fn sheet(harness: &Harness<'_, Bench>) -> (f32, SheetRest) {
    let rest = harness.state().shell.sheet;
    (PORTRAIT.y - handle(harness).top(), rest)
}

/// Presses at `from`, drags `by` points down (up where less than 0), checks the sheet is
/// `follows` high mid-drag, and lets go, each in frames of its own.
fn drag(harness: &mut Harness<'_, Bench>, from: egui::Pos2, by: f32, follows: f32) {
    let to = from + egui::vec2(0.0, by);
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(to);
    harness.run();
    assert_eq!(sheet(harness).0, follows, "mid-drag by {by}");
    harness.drop_at(to);
    harness.run();
}

/// Decision 94: in Touch mode a portrait window draws the Tools panel as a sheet along the
/// bottom, at half the window at first, its handle in place of the panel's edge and its
/// tab bar right under it; the Viewer and the Browser above it, each the window's width,
/// the Browser along the bottom though its place is kept at the left.
#[test]
fn a_portrait_window_in_touch_mode_draws_the_tools_panel_as_a_sheet_under_the_photo() {
    let harness = window(Mode::Touch, PORTRAIT);
    assert_eq!(sheet(&harness), (600.0, SheetRest::Half));
    assert!(
        harness
            .query_by_role_and_label(Role::Splitter, EDGE)
            .is_none()
    );
    let handle = handle(&harness);
    assert_eq!(handle.x_range(), egui::Rangef::new(0.0, PORTRAIT.x));
    let tab = harness.get_by_role_and_label(Role::Tab, "Adjust").rect();
    assert!(handle.bottom() <= tab.top() && tab.bottom() <= handle.bottom() + 56.0);
    // The Viewer under the Toolbar, the window's width.
    let viewer = harness
        .get_by_role_and_label(Role::Toolbar, "Viewer bar")
        .rect();
    assert_eq!(viewer.top(), toolbar(&harness).bottom());
    assert_eq!(viewer.x_range(), egui::Rangef::new(0.0, PORTRAIT.x));
    // The Browser along the bottom between the photo and the sheet, its bar at its start.
    let bar = harness
        .get_by_role_and_label(Role::Toolbar, "Browser bar")
        .rect();
    let list = harness.get_by_role_and_label(Role::List, "Browser").rect();
    assert_eq!((bar.left(), list.right()), (0.0, PORTRAIT.x));
    assert!(viewer.bottom() < list.top() && list.bottom() <= handle.top());
    assert!(
        harness
            .query_by_role_and_label(Role::Splitter, "Browser height")
            .is_some()
    );
    assert_eq!(
        harness.state().shell.browser.position,
        BrowserPosition::Left
    );
}

/// Dragging the handle moves the sheet with the finger and rests it at the nearest of its
/// three heights, never under its tab bar nor over the Toolbar; a drag on the tab bar moves
/// it too.
#[test]
fn dragging_the_handle_moves_the_sheet_between_its_three_heights() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    let from = handle(&harness).center();
    drag(&mut harness, from, 520.0, 100.0);
    assert_eq!(sheet(&harness), (100.0, SheetRest::Collapsed));
    let from = handle(&harness).center();
    drag(&mut harness, from, -1200.0, 1136.0);
    assert_eq!(sheet(&harness), (1136.0, SheetRest::Full));
    assert_eq!(handle(&harness).top(), toolbar(&harness).bottom());
    let from = harness.get_by_role_and_label(Role::Tab, "Adjust").rect();
    drag(&mut harness, from.center(), 500.0, 636.0);
    assert_eq!(sheet(&harness), (600.0, SheetRest::Half));
}

/// The Browser along the bottom over the sheet at half height, dragged to its most rows:
/// as many as fit above the sheet with the viewer bar kept, which stays over the photo and
/// out of the Browser's way, F6 still reaching both.
#[test]
fn the_browser_s_most_rows_over_the_sheet_leave_the_viewer_bar_its_room() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    harness.state_mut().shell.browser.position = BrowserPosition::Bottom;
    harness.state_mut().shell.browser.rows = 20;
    harness.run();
    let viewer = harness
        .get_by_role_and_label(Role::Toolbar, "Viewer bar")
        .rect();
    let bar = harness
        .get_by_role_and_label(Role::Toolbar, "Browser bar")
        .rect();
    assert_eq!(viewer.top(), toolbar(&harness).bottom());
    assert!(viewer.height() > 0.0);
    assert!(viewer.bottom() <= bar.top() && bar.top() < handle(&harness).top());
    for region in ["Menu", "Proof margin", HANDLE, "Browser height"] {
        harness.key_press(Key::F6);
        harness.run();
        assert_eq!(focused_name(&harness), region);
    }
}

/// The sheet raised mid-drag until the room above it is less than one of the Browser's rows
/// and the viewer bar: the Browser takes only what is left under the viewer bar, which keeps
/// its full height over the photo, uncovered.
#[test]
fn a_sheet_raised_over_the_browser_s_row_leaves_the_viewer_bar_its_height() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    let from = handle(&harness).center();
    let to = from - egui::vec2(0.0, 450.0);
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(to);
    harness.run();
    assert_eq!(sheet(&harness).0, 1050.0);
    let viewer = harness
        .get_by_role_and_label(Role::Toolbar, "Viewer bar")
        .rect();
    let list = harness.get_by_role_and_label(Role::List, "Browser").rect();
    assert_eq!(viewer.top(), toolbar(&harness).bottom());
    assert_eq!(viewer.height(), ViewerBar::height(&harness.ctx));
    assert!(viewer.bottom() <= list.top(), "{viewer:?}, {list:?}");
    harness.drop_at(to);
    harness.run();
}

/// The regions F6 gives the focus to in portrait: the Toolbar's menu button, the viewer
/// bar's first, the sheet's handle and the Browser's edge, in the order of every layout.
/// On the handle ↓ and ↑ step the sheet a height; at full height F6 passes over what it
/// covers.
#[test]
fn f6_reaches_the_sheet_s_handle_whose_arrows_step_its_height() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    let f6 = |harness: &mut Harness<'_, Bench>| {
        harness.key_press(Key::F6);
        harness.run();
        focused_name(harness)
    };
    let regions = ["Menu", "Proof margin", HANDLE, "Browser height", "Menu"];
    for region in regions {
        assert_eq!(f6(&mut harness), region);
    }
    for _ in 0..2 {
        f6(&mut harness);
    }
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(sheet(&harness), (100.0, SheetRest::Collapsed));
    for _ in 0..2 {
        harness.key_press(Key::ArrowUp);
        harness.run();
    }
    assert_eq!(sheet(&harness), (1136.0, SheetRest::Full));
    assert_eq!(focused_name(&harness), HANDLE);
    assert_eq!(f6(&mut harness), "Menu");
    assert_eq!(f6(&mut harness), HANDLE);
}

/// A landscape window in Touch mode, and a portrait one in Standard, keep the Tools panel
/// at the side with its edge; View › Touch Mode turns the portrait one's into the sheet.
#[test]
fn landscape_and_standard_keep_the_side_panel() {
    let landscape = egui::vec2(PORTRAIT.y, PORTRAIT.x);
    for (mode, size) in [(Mode::Touch, landscape), (Mode::Standard, PORTRAIT)] {
        let harness = window(mode, size);
        let case = format!("{mode:?}, {size:?}");
        assert!(
            harness
                .query_by_role_and_label(Role::Splitter, EDGE)
                .is_some(),
            "{case}"
        );
        assert!(
            harness
                .query_by_role_and_label(Role::Splitter, HANDLE)
                .is_none(),
            "{case}"
        );
    }
    let mut harness = window(Mode::Standard, PORTRAIT);
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    assert_eq!(sheet(&harness), (600.0, SheetRest::Half));
    assert!(
        harness
            .query_by_role_and_label(Role::Splitter, EDGE)
            .is_none()
    );
}

/// The sheet at each height in a portrait window in Touch mode: collapsed to its tab bar
/// under the photo and the Browser, at half the window, and at full height under the
/// Toolbar.
#[test]
fn the_sheet_at_each_height_is_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    let mut harness = window(Mode::Touch, PORTRAIT);
    for (rest, name) in [
        (SheetRest::Collapsed, "tools-sheet-collapsed"),
        (SheetRest::Half, "tools-sheet-half"),
        (SheetRest::Full, "tools-sheet-full"),
    ] {
        harness.state_mut().shell.sheet = rest;
        harness.run();
        results.add(harness.try_snapshot(name));
    }
}
