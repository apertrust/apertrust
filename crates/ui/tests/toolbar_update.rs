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

//! The Toolbar's Update button (decision 149; `docs/gui.md`, The Toolbar): at the panel's
//! end after the last item, with a rounded border, its icon and word, its word shown
//! whether the Toolbar's labels are on or not; a press reports [`ToolbarAction::Update`];
//! and as the panel narrows it goes under » last of all, after every button, and its item
//! there reports the same.

use apertrust_ui::components::{
    Toolbar, ToolbarAction, ToolbarButton, ToolbarEntry, UpdateButton, UpdateTip,
};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Icon, Picture, Theme};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const LOGO: Picture = Picture::new(
    "test-logo",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="12"><rect width="60" height="12"/></svg>"#,
);

/// The button's tooltip, a release build's.
fn tip() -> UpdateTip {
    let sentence = "Apertrust 0.2.0 is available. You have 0.1.0.";
    UpdateTip::new(sentence, LOGO, "0.1.0", "0.2.0").notes("Release Notes")
}

/// What the Toolbar reported.
#[derive(Default)]
struct Bench {
    reported: Vec<ToolbarAction>,
}

/// Browser, a flexible space, Undo and Redo.
fn entries() -> Vec<ToolbarEntry> {
    let button = |id, icon, name| ToolbarEntry::Button(ToolbarButton::new(id, icon, name));
    vec![
        button("browser", Icon::BrowserLeft, "Browser"),
        ToolbarEntry::FlexibleSpace,
        button("undo", Icon::Undo, "Undo"),
        button("redo", Icon::Redo, "Redo"),
    ]
}

/// A Toolbar of Browser, Undo and Redo, `width` wide, `labels` on or off, with the Update
/// button when `update`, in the dark theme.
fn bar(width: f32, labels: bool, update: bool) -> Harness<'static, Bench> {
    let height = Toolbar::height(&Theme::builtin(Builtin::Dark), labels) + 160.0;
    harness()
        .with_size(egui::vec2(width, height))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui_state(
            move |ui, bench: &mut Bench| {
                let entries = vec![
                    ToolbarEntry::Button(ToolbarButton::new(
                        "browser",
                        Icon::BrowserLeft,
                        "Browser",
                    )),
                    ToolbarEntry::FlexibleSpace,
                    ToolbarEntry::Button(ToolbarButton::new("undo", Icon::Undo, "Undo")),
                    ToolbarEntry::Button(ToolbarButton::new("redo", Icon::Redo, "Redo")),
                ];
                let button = update.then(|| UpdateButton::new(tip()));
                let bar = Toolbar::new()
                    .entries(entries)
                    .labels(labels)
                    .update(button);
                bench.reported.extend(bar.show(ui));
            },
            Bench::default(),
        )
}

#[test]
fn the_button_is_photographed_at_the_toolbar_s_end() {
    let mut harness = harness()
        .with_size(egui::vec2(560.0, 150.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui(|ui| {
            let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            ui.spacing_mut().item_spacing.y = 0.0;
            for labels in [false, true] {
                ui.push_id(labels, |ui| {
                    let button = UpdateButton::new(tip());
                    let bar = Toolbar::new().entries(entries()).labels(labels);
                    bar.update(Some(button)).show(ui);
                });
            }
        });
    harness.run();
    harness.snapshot("toolbar-update");
}

#[test]
fn the_button_shows_only_while_an_update_waits_and_its_word_whatever_labels_is() {
    for labels in [false, true] {
        let mut shown = bar(560.0, labels, true);
        shown.run();
        assert!(
            shown
                .query_by_role_and_label(Role::Button, "Update")
                .is_some()
        );
        let mut none = bar(560.0, labels, false);
        none.run();
        assert!(
            none.query_by_role_and_label(Role::Button, "Update")
                .is_none()
        );
    }
}

#[test]
fn a_press_reports_the_update() {
    let mut harness = bar(560.0, false, true);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Update")
        .click();
    harness.run();
    assert_eq!(harness.state().reported, [ToolbarAction::Update]);
}

/// Narrowing takes every button under » before the Update button, which goes last, and the
/// item under » reports the update.
#[test]
fn the_button_goes_under_the_more_menu_last_of_all() {
    let button = |harness: &Harness<'_, Bench>| {
        harness
            .query_by_role_and_label(Role::Button, "Update")
            .is_some()
    };
    let more = |harness: &Harness<'_, Bench>| {
        harness
            .query_by_role_and_label(Role::Button, "More actions")
            .is_some()
    };
    let (mut folded_buttons, mut folded_all) = (None, None);
    for width in (120..=560).rev().step_by(4) {
        let mut harness = bar(width as f32, false, true);
        harness.run();
        let has_button = button(&harness);
        let undo = harness
            .query_by_role_and_label(Role::Button, "Undo")
            .is_some();
        if has_button {
            // While it shows beside its panel's end, nothing it is last to fold has gone.
            assert!(!folded_all.is_some(), "back at {width}");
        }
        if !undo && has_button && folded_buttons.is_none() {
            folded_buttons = Some(width);
        }
        if !has_button && more(&harness) && folded_all.is_none() {
            folded_all = Some(width);
            assert!(!undo, "Undo went under » before the button at {width}");
        }
    }
    assert!(folded_buttons.is_some(), "the buttons fold first");
    assert!(folded_all.is_some(), "then the button");
    let mut harness = bar(folded_all.unwrap_or(0) as f32, false, true);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "More actions")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Update")
        .click();
    harness.run();
    assert_eq!(harness.state().reported, [ToolbarAction::Update]);
}
