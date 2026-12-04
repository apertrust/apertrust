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

//! A tool's Show on photo toggle in its header (decision 124; `docs/gui.md`, Show on
//! photo), checked by what a click does, what screen readers hear and what it paints.

mod common;

use apertrust_ui::components::{OnPhotoToggle, Section, SectionAction};
use apertrust_ui::gallery::Gallery;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Theme};
use egui::accesskit::Toggled;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotResults};

/// Rotate and perspective's header with its toggle, shown on the photo as `on` says, the
/// toggle enabled as `enabled` says, and what the header reported.
fn header(on: bool, enabled: bool) -> Harness<'static, Vec<SectionAction>> {
    harness()
        .with_size(egui::vec2(400.0, 120.0))
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            move |ui, actions: &mut Vec<SectionAction>| {
                let out = Section::new("Rotate and perspective", false)
                    .edits()
                    .reset(false)
                    .presets(true)
                    .on_photo(OnPhotoToggle {
                        on,
                        enabled,
                        name: "Show Rotate and perspective on photo",
                        tip: if on {
                            "Hide from photo"
                        } else {
                            "Show on photo"
                        },
                        why: Some("Wait for the photo to open"),
                    })
                    .show(ui, |_| {});
                actions.extend(out.actions);
            },
            Vec::new(),
        )
}

/// A click on the toggle reports it, and screen readers hear whether it is pressed.
#[test]
fn the_toggle_reports_a_click_and_says_whether_it_is_on() {
    for (on, toggled) in [(false, Toggled::False), (true, Toggled::True)] {
        let mut harness = header(on, true);
        harness.run();
        let toggle = harness.get_by_label("Show Rotate and perspective on photo");
        assert_eq!(toggle.accesskit_node().toggled(), Some(toggled), "{on}");
        toggle.click();
        harness.run();
        assert_eq!(*harness.state(), vec![SectionAction::OnPhoto], "{on}");
    }
}

/// It sits between the presets button and ⋯, as the wireframe's header has it.
#[test]
fn the_toggle_sits_between_the_presets_and_the_options() {
    let mut harness = header(false, true);
    harness.run();
    let left = |name: &str| harness.get_by_label(name).rect().left();
    let presets = left("Rotate and perspective presets");
    let toggle = left("Show Rotate and perspective on photo");
    let options = left("Rotate and perspective options");
    assert!(
        presets < toggle && toggle < options,
        "{presets} {toggle} {options}"
    );
}

/// Disabled, it reports no click and its tooltip says why.
#[test]
fn a_disabled_toggle_does_not_run_and_says_why() {
    let mut harness = header(false, false);
    harness.run();
    let toggle = harness.get_by_label("Show Rotate and perspective on photo");
    assert!(toggle.accesskit_node().is_disabled());
    toggle.hover();
    harness.run();
    harness.get_by_label("Wait for the photo to open");
    harness
        .get_by_label("Show Rotate and perspective on photo")
        .click();
    harness.run();
    assert!(harness.state().is_empty());
}

/// A header with no toggle given draws none.
#[test]
fn a_header_without_controls_on_the_photo_has_no_toggle() {
    let mut harness = harness()
        .with_size(egui::vec2(400.0, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui(|ui| {
            Section::new("Vignetting", false).edits().show(ui, |_| {});
        });
    harness.run();
    harness.get_by_label("Vignetting options");
    assert!(harness.query_by_label_contains("on photo").is_none());
}

/// The header with the toggle off, on and disabled, dark and light.
#[test]
fn the_toggle_off_on_and_disabled_in_dark_and_light() {
    let mut results = SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "on-photo-dark"),
        (Builtin::Light, "on-photo-light"),
    ] {
        results.extend(common::photograph_section(
            which,
            egui::vec2(380.0, 140.0),
            name,
            Gallery::show_on_photo_headers,
        ));
    }
    results.unwrap();
}
