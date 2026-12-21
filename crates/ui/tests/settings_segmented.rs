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

//! The settings' `Segmented` drawn as icons: each option's words its tooltip, and while the
//! row is disabled, why it is after them (`Segmented::why_disabled`).

use apertrust_ui::components::settings::Segmented;
use apertrust_ui::testing::harness;
use apertrust_ui::{Icon, Mode, Theme};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const WHY: &str = "Set by --conf for this run";

fn sides(enabled: bool, mode: Mode) -> Harness<'static> {
    let mut harness = harness()
        .with_size(vec2(300.0, 80.0))
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::default());
            apertrust_ui::set_mode(ctx, mode);
        })
        .build_ui(move |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                Segmented::new("Tools panel", &["Left", "Right"], Some(0))
                    .icons(&[Icon::ToolsPanelLeft, Icon::ToolsPanelRight])
                    .why_disabled(WHY)
                    .show(ui)
            });
        });
    harness.run();
    harness
}

fn hover_right(harness: &mut Harness<'static>) {
    let right = harness
        .get_by_role_and_label(Role::RadioButton, "Right")
        .rect();
    harness.hover_at(right.center());
    harness.run_steps(5);
}

#[test]
fn a_disabled_option_s_tooltip_says_why() {
    let mut harness = sides(false, Mode::Standard);
    hover_right(&mut harness);
    assert!(harness.query_by_label_contains(WHY).is_some());
}

#[test]
fn an_enabled_option_s_tooltip_is_its_words_alone() {
    let mut harness = sides(true, Mode::Standard);
    hover_right(&mut harness);
    assert!(
        harness.query_all_by_label("Right").count() >= 2,
        "the option and its tooltip"
    );
    assert!(harness.query_by_label_contains(WHY).is_none());
}

#[test]
fn a_disabled_option_tells_screen_readers_why_in_either_mode() {
    for mode in [Mode::Standard, Mode::Touch] {
        let harness = sides(false, mode);
        let right = harness.get_by_role_and_label(Role::RadioButton, "Right");
        let description = right.accesskit_node().description().unwrap_or_default();
        assert!(description.contains(WHY), "{mode:?}: {description:?}");
    }
}

fn with_words() -> Harness<'static> {
    let mut harness = harness()
        .with_size(vec2(300.0, 80.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(|ui| {
            Segmented::new("Interface", &["Standard", "Touch"], Some(0))
                .icons_with_words(&[Some(Icon::Laptop), Some(Icon::Tablet)])
                .show(ui);
        });
    harness.run();
    harness
}

#[test]
fn an_option_with_an_icon_and_words_keeps_its_words_as_its_name() {
    let harness = with_words();
    for words in ["Standard", "Touch"] {
        harness.get_by_role_and_label(Role::RadioButton, words);
    }
}

#[test]
fn an_option_with_an_icon_and_words_has_no_tooltip() {
    let mut harness = with_words();
    let touch = harness
        .get_by_role_and_label(Role::RadioButton, "Touch")
        .rect();
    harness.hover_at(touch.center());
    harness.run_steps(5);
    assert_eq!(
        harness.query_all_by_label("Touch").count(),
        1,
        "the option alone, no tooltip repeating it"
    );
}
