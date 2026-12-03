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

//! The layouts with type at Android's largest Font size, 200% (decisions 94 and 122): the
//! Tools panel's sections and the Toolbar, photographed. A changed image is reviewed like a
//! changed golden image, and accepted with `UPDATE_SNAPSHOTS=1 cargo test -p apertrust-ui
//! --test font_size`.

use apertrust_ui::components::{CursorWell, SaveState, Toolbar, WellCursor, WellGroup};
use apertrust_ui::gallery::{Gallery, toolbar_entries};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, FontSizes, Icon, Theme};
use egui_kittest::SnapshotResults;

/// What Android 14 makes of the built-in themes' type sizes at 200%, its table for that step
/// (`FontScaleConverterFactory`): large text growing less than small.
fn largest() -> FontSizes {
    FontSizes::new([
        (11.0, 22.0),
        (12.0, 24.0),
        (13.0, 25.0),
        (14.0, 26.0),
        (15.0, 27.0),
        (16.0, 28.0),
    ])
}

/// Sets `ctx` up as the app does on Android at Font size 200%.
fn install(ctx: &egui::Context) {
    apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark));
    apertrust_ui::set_font_sizes(ctx, Some(largest()));
}

/// The gallery's Tools panel at its usual width, 360 points, its sections' headers, tabs and
/// rows with their type at 200%.
#[test]
fn the_tools_panel_at_the_largest_font_size() {
    let mut harness = harness()
        .with_size(egui::vec2(380.0, 1200.0))
        .with_context_setup(install)
        .build_ui_state(
            |ui, gallery: &mut Gallery| {
                let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                gallery.show_tools_panel(ui, 360.0);
            },
            Gallery::new(Builtin::Dark),
        );
    harness.run();
    assert_eq!(apertrust_ui::theme(&harness.ctx).text.body, 25.0);
    harness.snapshot("font-size-200-tools-panel");
}

/// The default Toolbar with its labels, at a full window's width, its words at 200%.
#[test]
fn the_toolbar_at_the_largest_font_size() {
    let mut results = SnapshotResults::new();
    for (labels, name) in [
        (true, "font-size-200-toolbar-labels"),
        (false, "font-size-200-toolbar"),
    ] {
        let mut harness = harness()
            .with_size(egui::vec2(1200.0, 80.0))
            .with_context_setup(install)
            .build_ui(move |ui| {
                let select = [WellCursor::new(Icon::Select, "Select").key("Esc")];
                let pan = [WellCursor::new(Icon::Pan, "Pan").key("A")];
                let picks = [WellCursor::new(
                    Icon::PickWhiteBalance,
                    "White balance picker",
                )];
                let groups = [
                    WellGroup::new("Select", &select, 0),
                    WellGroup::new("Pan", &pan, 0),
                    WellGroup::new("Pick", &picks, 0),
                ];
                Toolbar::new()
                    .entries(toolbar_entries(ui.ctx(), &[]))
                    .labels(labels)
                    .saved(SaveState::Saved)
                    .cursors(CursorWell::new(&groups))
                    .show(ui);
            });
        harness.run();
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}
