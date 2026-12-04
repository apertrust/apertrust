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

//! The window's frame in Touch mode (decision 94; `docs/gui.md`, Touch mode's sizes),
//! photographed from the gallery's sections: the Toolbar 64 points high with its labels, as
//! the title bar with the menu button's menu open, its lines 44 high, and the caption
//! buttons in both styles, the viewer bar and the browser bar 48 with their buttons 44, and
//! the cursors' well 52 with its faces 44 × 44. Standard's pictures are the other tests'.

use apertrust_ui::components::{SaveState, Toolbar};
use apertrust_ui::gallery::{Gallery, toolbar_entries};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Mode, Theme};
use egui::accesskit::Role;
use egui_kittest::SnapshotResults;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// The gallery's section `show` in Touch mode, in the dark theme, at `scale` pixels a point
/// in a window `size` points large, drawn once, with the menu button's menu open on the
/// first frame where the section has it.
fn touch(
    size: egui::Vec2,
    scale: f32,
    show: fn(&mut Gallery, &mut egui::Ui),
) -> egui_kittest::Harness<'static, Gallery> {
    let mut harness = harness()
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui_state(
            move |ui, gallery: &mut Gallery| {
                let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                egui::Frame::new()
                    .inner_margin(12.0)
                    .show(ui, |ui| show(gallery, ui));
            },
            Gallery::new(Builtin::Dark).with_menu_open(),
        );
    harness.run();
    harness
}

#[test]
fn the_frame_in_touch_mode_is_photographed() {
    // Every picture's results in one, as kittest asks of several harnesses in a test.
    let mut results = SnapshotResults::new();
    let mut shell = touch(egui::vec2(1200.0, 1000.0), 1.0, Gallery::show_shell);
    shell.snapshot("touch-shell-dark");
    results.extend_harness(&mut shell);
    let mut well = touch(egui::vec2(600.0, 320.0), 2.0, Gallery::show_cursor_well);
    well.snapshot("touch-cursor-well-dark");
    results.extend_harness(&mut well);
    results.unwrap();
}

/// The parts measured as Touch mode's table gives them: the Toolbar's labelled buttons 56
/// high, the bars' buttons 44, the well's faces 44 × 44, Linux's caption buttons 44 × 44 and
/// the menu's lines 44 high; and every target named here 44 points at least each way: the
/// labelled buttons however short their word, the jobs spinner, the app's icon's menu
/// button, the well's faces and chevrons, and customise mode's Done.
#[test]
fn the_frame_s_targets_in_touch_mode_are_44_points_at_least() {
    let harness = touch(egui::vec2(1200.0, 1000.0), 1.0, Gallery::show_shell);
    let size = |role, name: &str| {
        let rect = harness
            .get_all_by_role_and_label(role, name)
            .next()
            .unwrap()
            .rect();
        (rect.width(), rect.height())
    };
    assert_eq!(size(Role::Button, "Import…").1, 56.0);
    assert_eq!(size(Role::Button, "Proof margin"), (44.0, 44.0));
    assert_eq!(size(Role::Button, "Sort"), (44.0, 44.0));
    // The last title bar's, in Linux's style.
    let minimise = harness
        .get_all_by_role_and_label(Role::Button, "Minimise")
        .last();
    let minimise = minimise.unwrap().rect();
    assert_eq!((minimise.width(), minimise.height()), (44.0, 44.0));
    let menu = harness
        .get_all_by_role(Role::MenuItem)
        .next()
        .unwrap()
        .rect();
    assert_eq!(menu.height(), 44.0);
    // The first Toolbar's labelled buttons and its spinner, then the first title bar's
    // menu button, the app's icon.
    let names = [
        "Import…",
        "Export…",
        "Reset",
        "Undo",
        "Redo",
        "Guides",
        "Copy edit",
        "Apply edit",
        "Jobs",
        "Menu",
    ];
    for name in names {
        let (width, height) = size(Role::Button, name);
        assert!(
            width >= 44.0 && height >= 44.0,
            "{name}: {width} × {height}"
        );
    }
    let well = touch(egui::vec2(600.0, 320.0), 1.0, Gallery::show_cursor_well);
    let face = well
        .get_all_by_role_and_label(Role::RadioButton, "Pan, A")
        .next()
        .unwrap();
    assert_eq!((face.rect().width(), face.rect().height()), (44.0, 44.0));
    for role in [Role::RadioButton, Role::Button] {
        for target in well.get_all_by_role(role) {
            let rect = target.rect();
            assert!(
                rect.width() >= 44.0 && rect.height() >= 44.0,
                "{role:?}: {rect:?}"
            );
        }
    }
    let customising = touch(
        egui::vec2(1600.0, 400.0),
        1.0,
        Gallery::show_toolbar_customising,
    );
    for done in customising.get_all_by_role(Role::DefaultButton) {
        let rect = done.rect();
        assert!(
            rect.width() >= 44.0 && rect.height() >= 44.0,
            "Done: {rect:?}"
        );
    }
}

/// The save warning folded to its sign, as at the Toolbar's least width, is a target 44
/// points wide in Touch mode, measured as wide as it is drawn, so it overlaps none of the
/// Toolbar's other buttons; in Standard it keeps its sign's own 24 points.
#[test]
fn the_folded_save_warning_is_a_44_point_target_in_touch_mode() {
    for (mode, width) in [(Mode::Touch, 44.0), (Mode::Standard, 24.0)] {
        let mut harness = harness()
            .with_size(egui::vec2(1600.0, 80.0))
            .with_context_setup(move |ctx| {
                apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
                apertrust_ui::set_mode(ctx, mode);
            })
            .build_ui(|ui| {
                Toolbar::new()
                    .entries(toolbar_entries(ui.ctx(), &[]))
                    .labels(true)
                    .saved(SaveState::Failed("disk full"))
                    .show(ui);
            });
        harness.run();
        let least = Toolbar::least_width(&harness.ctx).expect("a least width");
        harness.set_size(egui::vec2(least, 80.0));
        harness.run();
        let warning = harness
            .get_all_by_role_and_label(Role::Button, "Not saved")
            .next()
            .expect("the save warning")
            .rect();
        assert_eq!(warning.width(), width, "{mode:?}");
        if mode == Mode::Touch {
            assert_eq!(warning.height(), 44.0);
        }
        for button in harness.get_all_by_role(Role::Button) {
            let rect = button.rect();
            let other = rect != warning;
            assert!(
                !(other && rect.intersects(warning.shrink(0.5))),
                "{mode:?}: {:?} at {rect:?} runs over the warning at {warning:?}",
                button.accesskit_node().label()
            );
        }
    }
}

/// The sheet's Select buttons folded into Select ▾, as at the least window, are a
/// `toolbar_button` high, 44 points in Touch mode, inside the sheet bar's 48 above its
/// separator.
#[test]
fn the_folded_select_is_44_points_inside_the_sheet_bar_in_touch_mode() {
    let harness = touch(egui::vec2(560.0, 600.0), 1.0, |gallery, ui| {
        gallery.show_sheet(ui, false);
    });
    let select = harness.get_by_role_and_label(Role::Button, "Select").rect();
    let bar = harness
        .get_by_role_and_label(Role::Toolbar, "Import grid bar")
        .rect();
    assert_eq!(select.height(), 44.0);
    assert!(bar.contains_rect(select), "{select:?} outside {bar:?}");
}
