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
    // With no photos the Browser's first stop is the browser bar's ⋯, enabled in every state.
    for region in ["Menu", "Proof margin", HANDLE, "More"] {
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
    // With no photos the Browser's first stop is the browser bar's ⋯, enabled in every state.
    let regions = ["Menu", "Proof margin", HANDLE, "More", "Menu"];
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

/// F6 to the sheet's handle, past the Toolbar's region and the viewer bar's.
fn to_handle(harness: &mut Harness<'_, Bench>) {
    for _ in 0..3 {
        harness.key_press(Key::F6);
        harness.run();
    }
    assert_eq!(focused_name(harness), HANDLE);
}

/// Collapsed to its tab bar, the sheet draws no page under it: Tab from the handle passes
/// the tab bar and never reaches a control out of sight, and screen readers find no node
/// under the tab bar, at the window's foot.
#[test]
fn a_collapsed_sheet_s_page_takes_no_focus_and_has_no_node() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    harness.state_mut().shell.sheet = SheetRest::Collapsed;
    harness.run();
    to_handle(&mut harness);
    let shown = egui::Rect::from_min_max(handle(&harness).left_top(), PORTRAIT.to_pos2());
    for _ in 0..12 {
        harness.key_press(Key::Tab);
        harness.run();
        let focused = harness.get_by(|node| node.is_focused());
        let rect = focused.rect();
        let name = focused.accesskit_node().label().unwrap_or_default();
        assert!(
            rect.bottom() <= shown.top() || shown.contains_rect(rect),
            "{name} at {rect:?}"
        );
    }
    // But the panel's announcements, a live region under the tab bar, said and never shown.
    let foot = f64::from(PORTRAIT.y);
    let under = harness.query_all_by(|node| {
        node.role() != Role::Status && node.bounding_box().is_some_and(|b| b.y0 >= foot)
    });
    let under: Vec<_> = under
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect();
    assert!(under.is_empty(), "{under:?}");
}

/// At half height the page follows the tab bar in Tab's order: its first control, Scopes'
/// header, takes the focus after the tab bar's last.
#[test]
fn a_half_sheet_s_page_takes_the_focus_after_the_tab_bar() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    to_handle(&mut harness);
    for _ in 0..8 {
        harness.key_press(Key::Tab);
        harness.run();
        if focused_name(&harness) == "Tab options" {
            break;
        }
    }
    assert_eq!(focused_name(&harness), "Tab options");
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(focused_name(&harness), "Scopes");
}

/// A sheet collapsed then raised again shows the tab it showed, scrolled where it was.
#[test]
fn a_sheet_raised_again_keeps_its_tab_and_scroll() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    // A header in the scrolling part, under Scopes, which is pinned.
    let header = |harness: &Harness<'_, Bench>| {
        let header = harness.get_by_role_and_label(Role::Button, "Colour Balance");
        header.rect().top()
    };
    let top = header(&harness);
    // Over the scrolling part, at the window's foot.
    harness.hover_at(egui::pos2(PORTRAIT.x / 2.0, PORTRAIT.y - 10.0));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -200.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    });
    harness.run_steps(8);
    let scrolled = header(&harness);
    assert!(scrolled < top, "the page did not scroll");
    let tab = harness.state().shell.shown_tab().map(|tab| tab.id.clone());
    for rest in [SheetRest::Collapsed, SheetRest::Half] {
        harness.state_mut().shell.sheet = rest;
        harness.run();
    }
    assert_eq!(header(&harness), scrolled);
    let shown = harness.state().shell.shown_tab().map(|tab| tab.id.clone());
    assert_eq!(shown, tab);
}

/// Title typed in the Metadata tool at full height, where its fields show, with no press to
/// end it, then the sheet stepped down to its tab bar by a screen reader's Decrement on the
/// handle, which leaves the keyboard's focus in the field: the field is drawn no more to
/// see its focus leave, so its draft goes to the photo as the page goes, as on leaving its
/// tab (decision 110). A drag needs none of this, its press ending the field.
#[test]
fn a_metadata_draft_is_sent_as_the_sheet_collapses() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    tell_empty_metadata(&harness);
    harness.state_mut().shell.sheet = SheetRest::Full;
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(metadata::ID, &ctx);
    harness.run();
    type_title(&mut harness, "Morning market");
    let drafted = |sent: &[Command]| {
        let title = [("dc:title".to_owned(), Some("Morning market".to_owned()))];
        let draft = |command: &Command| matches!(command, Command::SetMetadata { fields, .. } if fields[..] == title);
        sent.iter().any(draft)
    };
    assert!(!drafted(&harness.state_mut().take_commands()));
    for _ in 0..2 {
        harness
            .get_by_role_and_label(Role::Splitter, HANDLE)
            .decrement_accesskit();
        harness.run();
    }
    assert_eq!(sheet(&harness), (100.0, SheetRest::Collapsed));
    let sent = harness.state_mut().take_commands();
    assert!(drafted(&sent), "{sent:?}");
}

/// Ctrl+E in a collapsed sheet chooses the Photos tab and opens Export, whose reveal waits
/// for the page: raised to half height, the page scrolls Export's header to the top of its
/// scrolling part and its button takes the focus, as Ctrl+E does where the page shows.
#[test]
fn ctrl_e_in_a_collapsed_sheet_reveals_export_once_it_is_raised() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    harness.state_mut().shell.sheet = SheetRest::Collapsed;
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(4);
    let button = "Export 1 photo";
    let shell = &harness.state().shell;
    assert_eq!(shell.workspace.panel_tab, PHOTOS);
    assert_eq!(shell.workspace.reveal, Some(export::ID));
    assert!(
        harness
            .query_by_role_and_label(Role::Button, button)
            .is_none_or(|node| !node.is_focused())
    );
    harness.state_mut().shell.sheet = SheetRest::Half;
    harness.run_steps(4);
    assert!(
        harness
            .get_by_role_and_label(Role::Button, button)
            .is_focused()
    );
    assert_eq!(harness.state().shell.workspace.reveal, None);
    // Right under Collections, pinned over the 4-point band, at the scrolling part's top.
    let header = harness.get_by_role_and_label(Role::Button, "Export").rect();
    let collections = harness
        .get_by_role_and_label(Role::Button, "Collections")
        .rect();
    let below = header.top() - collections.bottom();
    assert!((0.0..8.0).contains(&below), "{header:?} {collections:?}");
}

/// A reveal waiting for a collapsed sheet's page is dropped as another tab is chosen: back
/// in the Photos tab and raised, the sheet takes Export's button no focus.
#[test]
fn a_reveal_waiting_in_a_collapsed_sheet_is_dropped_as_another_tab_is_chosen() {
    let mut harness = window(Mode::Touch, PORTRAIT);
    harness.state_mut().shell.sheet = SheetRest::Collapsed;
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(4);
    assert_eq!(harness.state().shell.workspace.reveal, Some(export::ID));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num2);
    harness.run_steps(2);
    assert_eq!(harness.state().shell.workspace.panel_tab, ADJUST);
    assert_eq!(harness.state().shell.workspace.reveal, None);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num1);
    harness.state_mut().shell.sheet = SheetRest::Half;
    harness.run_steps(4);
    assert_eq!(harness.state().shell.workspace.panel_tab, PHOTOS);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Export 1 photo")
            .is_none_or(|node| !node.is_focused())
    );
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
