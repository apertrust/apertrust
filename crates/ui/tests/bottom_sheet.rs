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

//! A bottom sheet's handle (decision 94): a drag on it, or on what lies under it, moving
//! the sheet between its three rests, its keys, and what screen readers hear.

use apertrust_ui::components::{SheetHandle, SheetHeights, SheetRest};
use apertrust_ui::testing::harness;
use apertrust_ui::{Mode, Theme};
use egui::accesskit::{Action, Role};
use egui::{Key, Pos2, Sense, WidgetInfo, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// A sheet in a window 400 × 800 points, a 64-point Toolbar above it, with a tab under its
/// handle, as the Tools panel's tab bar is.
struct Sheet {
    rest: SheetRest,
    /// The tab's clicks.
    clicks: usize,
    /// The sheet as the last frame laid it out.
    laid: egui::Rect,
}

/// Collapsed to the handle and the tab, half the window, and up to the Toolbar.
const HEIGHTS: [f32; 3] = [100.0, 400.0, 736.0];
const NAME: &str = "Tools panel height";

fn sheet(rest: SheetRest) -> Harness<'static, Sheet> {
    let mut harness = harness()
        .with_size(vec2(400.0, 800.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            |ui, state: &mut Sheet| {
                let [collapsed, half, full] = HEIGHTS;
                let heights = SheetHeights::new(collapsed, half, full);
                let handle = SheetHandle::new(NAME, state.rest, heights);
                let laid = egui::Panel::bottom("sheet")
                    .exact_size(handle.height(ui.ctx()))
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        // The tab right under the handle, as the app lays out the tab bar.
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if let Some(rest) = handle.show(ui, 56.0) {
                            state.rest = rest;
                        }
                        let size = vec2(ui.available_width(), 56.0);
                        let (_, tab) = ui.allocate_exact_size(size, Sense::click());
                        tab.widget_info(|| WidgetInfo::labeled(Role::Tab, true, "Adjust"));
                        state.clicks += usize::from(tab.clicked());
                    });
                state.laid = laid.response.rect;
                egui::CentralPanel::default().show(ui, |_| {});
            },
            Sheet {
                rest,
                clicks: 0,
                laid: egui::Rect::NOTHING,
            },
        );
    harness.run();
    harness
}

/// The handle's middle, at the sheet's top, and the sheet's height.
fn handle(harness: &Harness<'_, Sheet>) -> (Pos2, f32) {
    let rect = harness.get_by_role_and_label(Role::Splitter, NAME).rect();
    let laid = harness.state().laid;
    assert_eq!(rect.top(), laid.top());
    (rect.center(), laid.height())
}

/// Presses at `from`, drags `by` points down (up where less than 0), checks the sheet
/// follows mid-drag at `follows` high, and lets go, each in frames of its own.
fn drag(harness: &mut Harness<'_, Sheet>, from: Pos2, by: f32, follows: f32) {
    let to = from + vec2(0.0, by);
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(to);
    harness.step();
    assert_eq!(handle(harness).1, follows, "mid-drag by {by}");
    harness.drop_at(to);
    harness.run();
}

#[test]
fn a_drag_of_the_handle_moves_the_sheet_and_rests_it_at_the_nearest_height() {
    let mut harness = sheet(SheetRest::Half);
    assert_eq!(handle(&harness).1, 400.0);
    // Up 100 points, nearer half than full: back to half.
    let (at, _) = handle(&harness);
    drag(&mut harness, at, -100.0, 500.0);
    assert_eq!(
        (harness.state().rest, handle(&harness).1),
        (SheetRest::Half, 400.0)
    );
    // Up 200, nearer full.
    drag(&mut harness, at, -200.0, 600.0);
    assert_eq!(
        (harness.state().rest, handle(&harness).1),
        (SheetRest::Full, 736.0)
    );
    // Never past the Toolbar, and down past half to collapsed.
    let (at, _) = handle(&harness);
    drag(&mut harness, at, -50.0, 736.0);
    assert_eq!(harness.state().rest, SheetRest::Full);
    drag(&mut harness, at, 550.0, 186.0);
    assert_eq!(
        (harness.state().rest, handle(&harness).1),
        (SheetRest::Collapsed, 100.0)
    );
    // A drag leaves the focus where it was.
    assert!(
        !harness
            .get_by_role_and_label(Role::Splitter, NAME)
            .is_focused()
    );
}

#[test]
fn a_drag_on_the_tab_under_the_handle_moves_the_sheet_and_its_click_stays() {
    let mut harness = sheet(SheetRest::Collapsed);
    let at = harness
        .get_by_role_and_label(Role::Tab, "Adjust")
        .rect()
        .center();
    drag(&mut harness, at, -250.0, 350.0);
    assert_eq!(harness.state().rest, SheetRest::Half);
    assert_eq!(harness.state().clicks, 0);
    harness.get_by_role_and_label(Role::Tab, "Adjust").click();
    harness.run();
    assert_eq!(
        (harness.state().clicks, harness.state().rest),
        (1, SheetRest::Half)
    );
}

#[test]
fn the_focused_handle_steps_with_the_arrows_and_screen_readers_hear_the_rest() {
    let mut harness = sheet(SheetRest::Half);
    let value = |harness: &Harness<'_, Sheet>| {
        let node = harness.get_by_role_and_label(Role::Splitter, NAME);
        let node = node.accesskit_node();
        (node.value(), node.numeric_value())
    };
    assert_eq!(value(&harness), (Some("Half height".into()), Some(400.0)));
    harness.get_by_role_and_label(Role::Splitter, NAME).focus();
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(harness.state().rest, SheetRest::Full);
    // Never past the ends.
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(harness.state().rest, SheetRest::Full);
    assert_eq!(value(&harness), (Some("Full height".into()), Some(736.0)));
    for _ in 0..3 {
        harness.key_press(Key::ArrowDown);
        harness.run();
    }
    assert_eq!(harness.state().rest, SheetRest::Collapsed);
    assert_eq!(value(&harness), (Some("Collapsed".into()), Some(100.0)));
    // The arrows stay with the handle rather than moving the focus.
    let splitter = harness.get_by_role_and_label(Role::Splitter, NAME);
    assert!(splitter.is_focused());
    // Lowest, it can only be stepped up, a rest at a time.
    let data = splitter.accesskit_node().data().clone();
    assert!(data.supports_action(Action::Increment));
    assert!(!data.supports_action(Action::Decrement));
    splitter.increment_accesskit();
    harness.run();
    assert_eq!(harness.state().rest, SheetRest::Half);
}

#[test]
fn the_nearest_rest_is_the_lower_where_two_are_as_near() {
    let heights = SheetHeights::new(100.0, 400.0, 700.0);
    assert_eq!(heights.nearest(250.0), SheetRest::Collapsed);
    assert_eq!(heights.nearest(251.0), SheetRest::Half);
    assert_eq!(heights.nearest(550.0), SheetRest::Half);
    assert_eq!(heights.nearest(900.0), SheetRest::Full);
    // Each rest at least the one below it, in a window too short for them.
    let short = SheetHeights::new(100.0, 60.0, 80.0);
    assert_eq!(short.of(SheetRest::Half), 100.0);
    assert_eq!(short.of(SheetRest::Full), 100.0);
}
