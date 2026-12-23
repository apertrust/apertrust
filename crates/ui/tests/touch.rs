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
//! the cursors' well 52 with its faces 44 × 44; and the Tools panel, its tab bar 56 high
//! with the tabs' names, a section's header 48 with its rocker's slot 44 × 48, slider rows
//! 64, one-line rows 48, and every end item and header button a 44-point target. Standard's
//! pictures are the other tests'.

use apertrust_ui::components::{
    ChoiceBox, Fact, FactCut, FactEnd, FactList, FindBar, SaveState, Segmented, Toolbar,
};
use apertrust_ui::gallery::{Gallery, toolbar_entries};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Icon, Mode, Theme};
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
/// labelled buttons however short their word, the Overlays button and its chevron, the jobs spinner,
/// the app's icon's menu button, the well's faces and chevrons, and customise mode's Done.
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
    // The browser bar's ⋯, in Sort's and Zoom's place.
    assert_eq!(size(Role::Button, "More"), (44.0, 44.0));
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
    // The first Toolbar's labelled buttons, the viewer bar's Overlays and its spinner, then the first title bar's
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
        "Overlays",
        "Overlays options",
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
        .get_all_by_role_and_label(Role::RadioButton, "Select, Esc")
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

/// The Tools panel in Touch mode, 360 points wide, and a tool's section in it, photographed:
/// the tab bar with the tabs' names, » and ⋮; the sections' headers and their buttons; the
/// slider rows; and a section with a rocker, sliders, a choice, a switch, a group and end
/// items.
#[test]
fn the_tools_panel_in_touch_mode_is_photographed() {
    let mut results = SnapshotResults::new();
    let mut panel = touch(egui::vec2(400.0, 600.0), 1.0, |gallery, ui| {
        gallery.show_tools_panel(ui, 360.0);
    });
    panel.snapshot("touch-tools-panel-dark");
    results.extend_harness(&mut panel);
    let mut section = touch(egui::vec2(384.0, 620.0), 1.0, tool_section);
    section.snapshot("touch-tool-section-dark");
    results.extend_harness(&mut section);
    results.unwrap();
}

/// The gallery's tool section at the Tools panel's width in Touch mode, 360 points.
fn tool_section(gallery: &mut Gallery, ui: &mut egui::Ui) {
    ui.set_width(360.0);
    gallery.show_tool_section(ui);
}

/// A node's size, found by its role and its name.
fn size_of(harness: &egui_kittest::Harness<'_, Gallery>, role: Role, name: &str) -> (f32, f32) {
    let rect = harness
        .get_all_by_role_and_label(role, name)
        .next()
        .unwrap_or_else(|| panic!("{role:?} {name}"))
        .rect();
    (rect.width(), rect.height())
}

/// The Tools panel's parts measured as Touch mode's table gives them: the tab bar 56 high,
/// » and ⋮ 44 wide; a header 48 high, its rocker's slot 44 × 48 and its buttons 44 × 44;
/// slider rows 64 apart, their picker 44 × 44; one-line rows 48 high, a choice's, a
/// switch's and a group's, the choice's kept marker 44 × 44 before its quad; every end item
/// 44 high, an icon's 44 wide too; and a tool's segmented choice's options and Collections'
/// open box 44 high, none running over another.
#[test]
fn the_tools_panel_s_targets_in_touch_mode_are_44_points_at_least() {
    let panel = touch(egui::vec2(400.0, 600.0), 1.0, |gallery, ui| {
        gallery.show_tools_panel(ui, 360.0);
    });
    assert_eq!(size_of(&panel, Role::TabList, "Tools panel tabs").1, 56.0);
    // Each as wide as a target, as high as the tabs.
    assert_eq!(size_of(&panel, Role::Button, "More tabs"), (44.0, 52.0));
    assert_eq!(size_of(&panel, Role::Button, "Tab options"), (44.0, 52.0));

    let section = touch(egui::vec2(384.0, 620.0), 1.0, tool_section);
    let size = |role, name: &str| size_of(&section, role, name);
    assert_eq!(size(Role::Button, "Vignetting").1, 48.0);
    assert_eq!(size(Role::Button, "Apply Vignetting"), (44.0, 48.0));
    for button in [
        "Reset Vignetting",
        "Vignetting presets",
        "Vignetting options",
    ] {
        assert_eq!(size(Role::Button, button), (44.0, 44.0), "{button}");
    }
    let top = |name: &str| {
        let mut slider = section.get_all_by_role_and_label(Role::Slider, name);
        slider.next().unwrap().rect().top()
    };
    let apart = top("Vignetting saturation") - top("Vignetting brightness");
    assert_eq!(apart, 64.0);
    assert_eq!(size(Role::ComboBox, "Vignetting shape").1, 48.0);
    // The choice's kept marker, a target before its quad, running over neither.
    let marker = section
        .get_all_by_role_and_label(Role::Button, "Keep Vignetting shape")
        .next()
        .unwrap()
        .rect();
    assert_eq!((marker.width(), marker.height()), (44.0, 44.0));
    let quad = section
        .get_all_by_role_and_label(Role::Button, "Pick the centre on the photo")
        .next()
        .unwrap()
        .rect();
    assert!(
        marker.right() <= quad.left(),
        "{marker:?} runs over {quad:?}"
    );
    assert_eq!(size(Role::Switch, "Automatic ratio").1, 48.0);
    assert_eq!(size(Role::Button, "Position").1, 48.0);
    for icon in [
        "Brightness: pick from the photo",
        "Pick the centre on the photo",
        "Centre: pick from the photo",
        "Centre the vignette",
        "Centre presets",
    ] {
        assert_eq!(size(Role::Button, icon), (44.0, 44.0), "{icon}");
    }
    assert_eq!(size(Role::Button, "Fit the ratio to the photo").1, 44.0);

    // A fact's end item, as Metadata's Show in Folder, Find Tool's ✕, a tool's segmented
    // choice, as Exposure's mode, and Collections' open box.
    let elsewhere = touch(egui::vec2(384.0, 300.0), 1.0, |_, ui| {
        ui.set_width(360.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        FindBar::new("sky", true).show(ui);
        Segmented::new("Exposure mode", &["Manual", "Automatic"], 0)
            .full_width()
            .show(ui);
        ChoiceBox::new("What is open", "Lisbon").show(ui, 300.0, |_, _, _| "Lisbon".into());
        let end = FactEnd {
            icon: Icon::ShowInFolder,
            name: "Show in Folder",
            enabled: true,
            tip: None,
        };
        let folder = Fact {
            label: "Folder",
            value: Some("~/Pictures/Lisbon"),
            tip: "~/Pictures/Lisbon",
            cut: FactCut::Middle,
            end: Some(end),
            enabled: true,
            different: None,
        };
        FactList::new("Basic", &[folder]).show(ui);
    });
    let size = |role, name: &str| size_of(&elsewhere, role, name);
    assert_eq!(size(Role::Button, "Show in Folder"), (48.0, 44.0));
    assert_eq!(size(Role::Button, "Close search"), (44.0, 44.0));
    assert_eq!(size(Role::RadioButton, "Manual").1, 44.0);
    assert_eq!(size(Role::RadioButton, "Automatic").1, 44.0);
    assert_eq!(size(Role::ComboBox, "What is open").1, 44.0);
    // None of them runs over another.
    let targets: Vec<_> = [Role::Button, Role::RadioButton, Role::ComboBox]
        .into_iter()
        .flat_map(|role| elsewhere.get_all_by_role(role))
        .map(|node| {
            (
                node.accesskit_node().label().unwrap_or_default(),
                node.rect(),
            )
        })
        .collect();
    for (i, (name, rect)) in targets.iter().enumerate() {
        for (other, at) in &targets[i + 1..] {
            assert!(
                !rect.intersects(at.shrink(0.5)),
                "{name} at {rect:?} runs over {other} at {at:?}"
            );
        }
    }
}

/// A fact's end item, as Metadata's Show in Folder, a target 44 points high in Touch mode,
/// stays inside its row, which grows to hold it, and so runs over neither the row above it
/// nor the one below.
#[test]
fn a_fact_s_end_item_runs_over_no_other_row_in_touch_mode() {
    let list = touch(egui::vec2(384.0, 200.0), 1.0, |_, ui| {
        ui.set_width(360.0);
        let fact = |label, end| Fact {
            label,
            value: Some("~/Pictures/Lisbon"),
            tip: "~/Pictures/Lisbon",
            cut: FactCut::Middle,
            end,
            enabled: true,
            different: None,
        };
        let end = FactEnd {
            icon: Icon::ShowInFolder,
            name: "Show in Folder",
            enabled: true,
            tip: None,
        };
        let facts = [
            fact("File", None),
            fact("Folder", Some(end)),
            fact("Size", None),
        ];
        FactList::new("Basic", &facts).show(ui);
    });
    let button = list
        .get_all_by_role_and_label(Role::Button, "Show in Folder")
        .next()
        .unwrap()
        .rect();
    assert_eq!(button.height(), 44.0);
    let rows: Vec<_> = (list.get_all_by_role(Role::ListItem))
        .map(|row| (row.accesskit_node().label().unwrap_or_default(), row.rect()))
        .collect();
    assert_eq!(rows.len(), 3);
    let folder = &rows[1].1;
    assert!(
        folder.top() <= button.top() && button.bottom() <= folder.bottom(),
        "{button:?} outside its row {folder:?}"
    );
    for (name, row) in [&rows[0], &rows[2]] {
        assert!(
            !row.intersects(button.shrink(0.5)),
            "Show in Folder at {button:?} runs over {name} at {row:?}"
        );
    }
}
