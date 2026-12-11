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
//! Tools panel's sections, a tool's rows, the Toolbar and the Settings dialog's rows and a
//! list they open, photographed, each height holding its text. A changed image is reviewed
//! like a changed golden image, and accepted with `UPDATE_SNAPSHOTS=1 cargo test -p
//! apertrust-ui --test font_size`.

use apertrust_ui::components::{
    Choice, ChoiceStyle, CursorWell, Mark, PanelBody, Quad, SaveState, Section, TabBar, Toolbar,
    WellCursor, WellGroup,
};
use apertrust_ui::gallery::{Gallery, toolbar_entries};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, FontSizes, Icon, Locale, Mode, Theme};
use egui::accesskit::Role;
use egui_kittest::SnapshotResults;
use egui_kittest::kittest::Queryable as _;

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

/// The heights that hold text, the theme's and the bars', are their own at the theme's type
/// sizes, in Standard and in Touch mode, and grow with the type at 200%, Touch mode's own
/// staying the floor.
#[test]
fn the_heights_grow_with_the_type_and_are_their_own_at_its_sizes() {
    for mode in [Mode::Standard, Mode::Touch] {
        let ctx = egui::Context::default();
        apertrust_ui::install(&ctx, Theme::builtin(Builtin::Dark));
        apertrust_ui::set_mode(&ctx, mode);
        let own = Theme::builtin(Builtin::Dark).in_mode(mode);
        let t = apertrust_ui::theme(&ctx);
        assert_eq!(t.sizes, own.sizes, "{mode:?}");
        assert_eq!(Toolbar::height(&t, true), own.sizes.toolbar_labelled);
        assert_eq!(TabBar::height(&ctx, true), 56.0);

        apertrust_ui::set_font_sizes(&ctx, Some(largest()));
        let t = apertrust_ui::theme(&ctx);
        // The caption at 22 points, a line 28.6 high: the Toolbar's 35 over the word and 6
        // under it, and 6 round the item; the tab's 33 over its name and 4 under it, and the
        // strip's 4.
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(
            near(Toolbar::height(&t, true), 35.0 + 28.6 + 12.0),
            "{mode:?}"
        );
        assert!(near(TabBar::height(&ctx, true), 33.0 + 28.6 + 4.0 + 4.0));
        assert_eq!(Toolbar::height(&t, false), own.sizes.toolbar);
        // The body at 25 points, a line 32.5 high; a section's title at 27, 35.1.
        let header = (35.1 + 8.0_f32).max(own.sizes.section_header);
        assert!(near(t.sizes.section_header, header), "{mode:?}");
        assert_eq!(t.sizes.row, 32.5 + 8.0);
        assert_eq!(
            t.sizes.panel_line,
            (32.5 + 6.0_f32).max(own.sizes.panel_line)
        );
    }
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

/// A tool's section alone, 360 points wide, its type at 200%: its header with a rocker, slider
/// rows, a choice, a switch, a collapsible group and end items, each row holding its text.
#[test]
fn a_tool_s_section_at_the_largest_font_size() {
    let mut harness = harness()
        .with_size(egui::vec2(384.0, 420.0))
        .with_context_setup(install)
        .build_ui_state(
            |ui, gallery: &mut Gallery| {
                let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                egui::Frame::new().inner_margin(12.0).show(ui, |ui| {
                    ui.set_width(360.0);
                    gallery.show_tool_section(ui);
                });
            },
            Gallery::new(Builtin::Dark),
        );
    harness.run();
    harness.snapshot("font-size-200-tool-section");
}

/// Colour calibration's section in Touch mode, 360 points wide as on a tablet, its type at
/// 200%, photographed with its Adaptation and Illuminant rows: its seven tabs too wide for
/// the line, each name keeping at least its first two characters and its padding, R, G and
/// B whole.
#[test]
fn colour_calibration_s_tabs_and_rows_at_the_largest_font_size() {
    let say = |id: &str| {
        apertrust_ui::Translator::new(Locale::EnGb).text(&format!("tool-colour_calibration-{id}"))
    };
    let names = [
        "adaptation",
        "red",
        "green",
        "blue",
        "colourfulness",
        "brightness",
        "black_and_white",
    ]
    .map(|tab| say(&format!("tab-{tab}")));
    let tab_names = names.clone();
    let mut harness = harness()
        .with_size(egui::vec2(384.0, 240.0))
        .with_context_setup(|ctx| {
            install(ctx);
            apertrust_ui::set_mode(ctx, Mode::Touch);
        })
        .build_ui(move |ui| {
            let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, panel);
            let tabs = tab_names.each_ref().map(String::as_str);
            let adaptations = ["best", "classic", "original", "simple", "none"]
                .map(|option| say(&format!("control-method-option-{option}")));
            let adaptations = adaptations.each_ref().map(String::as_str);
            let illuminants = [
                "no_correction",
                "tungsten",
                "daylight",
                "equal_energy",
                "fluorescent",
                "led",
                "black_body",
                "custom",
            ]
            .map(|option| say(&format!("control-light-option-{option}")));
            let illuminants = illuminants.each_ref().map(String::as_str);
            let (adaptation, illuminant) =
                (say("control-method-label"), say("control-light-label"));
            egui::Frame::new().inner_margin(12.0).show(ui, |ui| {
                ui.set_width(360.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                PanelBody::new().show(ui, |ui| {
                    Section::new("Colour calibration", true)
                        .edits()
                        .tabs(&tabs, 0)
                        .show(ui, |ui| {
                            Choice::new(&adaptation, &adaptations, 0)
                                .style(ChoiceStyle::Blended)
                                .mark(Mark::None)
                                .show(ui);
                            Choice::new(&illuminant, &illuminants, 2)
                                .style(ChoiceStyle::Blended)
                                .mark(Mark::None)
                                .quad(Quad {
                                    icon: Icon::Pick,
                                    name: "Illuminant from area",
                                    active: false,
                                    enabled: true,
                                    tip: None,
                                })
                                .show(ui);
                        });
                });
            });
        });
    harness.run();
    let xs = apertrust_ui::theme(&harness.ctx).spacing.xs;
    for name in &names {
        let tab = harness.get_by_role_and_label(Role::Tab, name).rect();
        let (shown, drawn) = drawn(&harness, name);
        let start: String = name.chars().take(2).collect();
        // Never "…" alone: its first two characters at least, a single letter whole.
        assert!(shown.starts_with(&start), "{name} shows {shown}");
        // Its padding kept at each end, R, G and B's included.
        assert!(
            drawn.left() >= tab.left() + xs - 0.01 && drawn.right() <= tab.right() - xs + 0.01,
            "{name} drawn over {drawn:?} in {tab:?}"
        );
    }
    harness.snapshot("font-size-200-colour-calibration");
}

/// What the text drawn for `text` shows, cut or whole, and where.
fn drawn<State>(harness: &egui_kittest::Harness<'_, State>, text: &str) -> (String, egui::Rect) {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some((
                shape
                    .galley
                    .rows
                    .iter()
                    .flat_map(|row| row.glyphs.iter().map(|glyph| glyph.chr))
                    .collect(),
                shape.galley.rect.translate(shape.pos.to_vec2()),
            )),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{text} is not drawn"))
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

/// The Settings dialog's rows, the gallery's, in Standard mode with their type at 200%: each
/// row, its box and its label holding their text; then Theme's list open, each line holding
/// its words.
#[test]
fn the_settings_rows_at_the_largest_font_size() {
    let mut results = SnapshotResults::new();
    for (open, name) in [
        (false, "font-size-200-settings"),
        (true, "font-size-200-settings-list"),
    ] {
        let mut gallery = Gallery::new(Builtin::Dark);
        let mut harness = harness()
            .with_size(egui::vec2(600.0, 1240.0))
            .with_context_setup(|ctx| {
                install(ctx);
                apertrust_ui::set_locale(ctx, Locale::EnGb);
            })
            .build_ui(move |ui| {
                let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                egui::Frame::new()
                    .inner_margin(20.0)
                    .show(ui, |ui| gallery.show_settings(ui));
            });
        harness.run();
        if open {
            harness
                .get_by_role_and_label(Role::ComboBox, "Theme")
                .click();
            harness.run();
        }
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}
