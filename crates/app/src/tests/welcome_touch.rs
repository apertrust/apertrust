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

//! The Welcome assistant filling the window in Touch mode, in the app's frame (decision 155):
//! the steps a header of dots, the page reaching the window's edges and its buttons working
//! as in Standard, the layout following the mode as it changes.

use egui::accesskit::Role;
use egui_kittest::Harness;

use super::benches::bench_welcoming;
use super::*;
use crate::settings::registry::INTERFACE_MODE;
use crate::testing::settings::Folder;

fn set_mode(harness: &mut Harness<'_, Bench>, mode: &'static str) {
    let ctx = harness.ctx.clone();
    let app = &mut harness.state_mut().app;
    set_in_settings(
        &mut app.shell,
        &mut app.keeper,
        INTERFACE_MODE.id,
        mode,
        &ctx,
    );
    harness.run();
}

/// Where the steps are drawn, in order, and the first option of the page.
fn layout(harness: &Harness<'_, Bench>) -> (Vec<egui::Rect>, egui::Rect) {
    let steps = harness
        .get_by_role_and_label(Role::List, "Setup steps")
        .get_all_by_role(Role::ListItem)
        .map(|item| item.rect())
        .collect();
    let row = harness
        .get_all_by_role(Role::ListBoxOption)
        .next()
        .expect("the page has options")
        .rect();
    (steps, row)
}

/// In Touch mode the frame draws the steps as a row of dots in a header and the page across
/// the window; Next goes on and is kept; and back in Standard the steps are a column in the
/// first column again, the page in the second.
#[test]
fn touch_mode_draws_the_header_and_the_page_across_the_window_and_follows_the_mode() {
    let folder = Folder::new("welcome-touch");
    let mut harness = bench_welcoming(&folder);
    let width = harness.ctx.content_rect().width();
    let (steps, row) = layout(&harness);
    assert!(
        steps.iter().all(|s| s.center().x < width / 3.0),
        "{steps:?}"
    );
    assert!(row.left() > width / 3.0, "{row:?}");

    set_mode(&mut harness, "touch");
    let (steps, row) = layout(&harness);
    assert_eq!(steps.len(), 5);
    assert!(
        steps.iter().all(|s| s.center().y == steps[0].center().y),
        "{steps:?}"
    );
    assert!(
        steps.iter().all(|s| s.center().x > width / 2.0),
        "{steps:?}"
    );
    assert!(
        row.left() < width / 8.0 && row.right() > width * 7.0 / 8.0,
        "{row:?}"
    );
    assert!(row.top() > steps[0].bottom(), "{row:?} under {steps:?}");

    harness.get_by_role_and_label(Role::Button, "Next").click();
    harness.run();
    harness.state_mut().shell.recents.flush();
    let kept = std::fs::read_to_string(folder.0.join("state.toml")).unwrap_or_default();
    assert!(kept.contains("step = \"editing\""), "{kept}");

    set_mode(&mut harness, "standard");
    let (steps, row) = layout(&harness);
    assert!(
        steps.iter().all(|s| s.center().x < width / 3.0),
        "{steps:?}"
    );
    assert!(row.left() > width / 3.0, "{row:?}");
}
