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

//! The line row and a toggle's end items (decision 107; `docs/gui.md`, Line rows and end
//! items): what each end item reports, the Tab order, a menu button's menu, a toggle's
//! end item that never toggles it, an action's button showing its state, a warning at its
//! start, and the gallery's Line rows section photographed at
//! twice the size in the dark and the light theme, and with its menu open. Accepted with
//! `UPDATE_SNAPSHOTS=1 cargo test -p apertrust-ui --test line_row`, reviewed like a golden
//! image.

mod common;

use apertrust_ui::components::{
    Choice, ChoiceAction, EndAction, EndItem, LineAction, LineRow, LineStart, PickerAction,
    PickerButton, SliderRow, ToggleRow,
};
use apertrust_ui::gallery::Gallery;
use apertrust_ui::popup::{Entry, Item};
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Icon, Theme};
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// A line row of a label, a picker, an icon button, a text button and a menu button, and a
/// toggle with a text button, with what each reported.
#[derive(Default)]
struct Lines {
    label: &'static str,
    on: bool,
    line: Vec<LineAction>,
    toggled: Vec<bool>,
    toggle_end: Vec<(usize, EndAction)>,
}

fn lines(label: &'static str, width: f32) -> Harness<'static, Lines> {
    let mut harness = harness()
        .with_size(egui::vec2(width, 120.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui_state(
            |ui, lines: &mut Lines| {
                let line = LineRow::new(
                    LineStart::Label(lines.label),
                    vec![
                        EndItem::Picker(PickerButton::new("Range: pick from the photo", false)),
                        EndItem::Icon {
                            icon: Icon::Camera,
                            name: "Read exposure",
                            promise: Some("From the Exposure tool."),
                            enabled: true,
                        },
                        EndItem::Text {
                            label: "Set",
                            name: "Set from above",
                            promise: None,
                            enabled: true,
                        },
                        EndItem::Menu {
                            icon: Icon::Presets,
                            name: "Reset primaries",
                            promise: None,
                            enabled: true,
                            entries: vec![
                                Entry::Item(Item::new("smooth", "Smooth")),
                                Entry::Item(Item::new("unmodified", "Unmodified")),
                            ],
                        },
                    ],
                )
                .show(ui);
                lines.line.extend(line);
                let (toggled, end) = ToggleRow::new("Reverse all", lines.on)
                    .end(vec![EndItem::Text {
                        label: "Set from above",
                        name: "Set from above, again",
                        promise: None,
                        enabled: !lines.on,
                    }])
                    .show_with_end(ui);
                if let Some(on) = toggled {
                    lines.on = on;
                    lines.toggled.push(on);
                }
                lines.toggle_end.extend(end);
            },
            Lines {
                label,
                ..Lines::default()
            },
        );
    harness.run();
    harness
}

/// Each end item reports its own press, by its index, and the menu button its menu's
/// choice; the menu button says it has a menu and whether it is open.
#[test]
fn each_end_item_reports_its_press_and_a_menu_its_choice() {
    let mut harness = lines("Auto tune levels", 320.0);
    harness
        .get_by_role_and_label(Role::Button, "Range: pick from the photo")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Read exposure")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Set from above")
        .click();
    harness.run();
    let menu = harness.get_by_role_and_label(Role::Button, "Reset primaries");
    assert_eq!(menu.accesskit_node().data().is_expanded(), Some(false));
    menu.click();
    harness.run();
    let menu = harness.get_by_role_and_label(Role::Button, "Reset primaries");
    assert_eq!(menu.accesskit_node().data().is_expanded(), Some(true));
    harness
        .get_by_role_and_label(Role::MenuItem, "Smooth")
        .click();
    harness.run();
    assert_eq!(
        harness.state().line,
        [
            LineAction::End(0, EndAction::Picker(PickerAction::On { area: false })),
            LineAction::End(1, EndAction::Pressed),
            LineAction::End(2, EndAction::Pressed),
            LineAction::End(3, EndAction::Chosen("smooth".to_owned())),
        ]
    );
}

/// The Tab order is the reading order: the end items left to right, then the toggle and
/// its end item.
#[test]
fn tab_meets_the_end_items_in_reading_order() {
    let mut harness = lines("Auto tune levels", 320.0);
    let mut met = Vec::new();
    for _ in 0..6 {
        harness.key_press(Key::Tab);
        harness.run();
        let focused = harness.get_by(|node| node.is_focused());
        met.push(focused.accesskit_node().label().unwrap_or_default());
    }
    assert_eq!(
        met,
        [
            "Range: pick from the photo",
            "Read exposure",
            "Set from above",
            "Reset primaries",
            "Reverse all",
            "Set from above, again",
        ]
    );
}

/// A press on a toggle's end item is the item's, never the toggle's; a press elsewhere on
/// the row toggles it, and the item, disabled while the toggle is on, takes none.
#[test]
fn a_toggle_s_end_item_never_toggles_it() {
    let mut harness = lines("Auto tune levels", 320.0);
    harness
        .get_by_role_and_label(Role::Button, "Set from above, again")
        .click();
    harness.run();
    assert_eq!(harness.state().toggle_end, [(0, EndAction::Pressed)]);
    assert!(harness.state().toggled.is_empty());
    harness
        .get_by_role_and_label(Role::Switch, "Reverse all")
        .click();
    harness.run();
    assert_eq!(harness.state().toggled, [true]);
    let item = harness.get_by_role_and_label(Role::Button, "Set from above, again");
    assert!(item.accesskit_node().is_disabled());
    // A press on it, disabled, neither toggles the row nor runs it.
    item.click();
    harness.run();
    assert_eq!(harness.state().toggled, [true]);
    assert_eq!(harness.state().toggle_end, [(0, EndAction::Pressed)]);
}

/// The label is cut first, with …, never an end item: at a narrow width every end item is
/// still drawn whole.
#[test]
fn the_label_is_cut_before_any_end_item() {
    let harness = lines("A label far too long to fit beside its end items", 220.0);
    for name in [
        "Range: pick from the photo",
        "Read exposure",
        "Set from above",
        "Reset primaries",
    ] {
        let node = harness.get_by_role_and_label(Role::Button, name);
        let rect = node.rect();
        assert!(
            rect.right() <= 220.0 && rect.width() >= 18.0,
            "{name}: {rect:?}"
        );
    }
}

/// The gallery's Line rows section in the dark and the light theme.
#[test]
fn the_line_rows_in_the_dark_and_the_light_theme() {
    let size = egui::vec2(330.0, 230.0);
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "line-row-dark"),
        (Builtin::Light, "line-row-light"),
    ] {
        results.extend(common::photograph_section(
            which,
            size,
            name,
            Gallery::show_line_rows,
        ));
    }
}

/// The gallery's slider warnings, one on and one off, in the dark and the light theme.
#[test]
fn the_slider_warnings_in_the_dark_and_the_light_theme() {
    let size = egui::vec2(330.0, 150.0);
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [
        (Builtin::Dark, "slider-warning-dark"),
        (Builtin::Light, "slider-warning-light"),
    ] {
        results.extend(common::photograph_section(
            which,
            size,
            name,
            Gallery::show_slider_warnings,
        ));
    }
}

/// A slider's warning is heard as the slider's description while it shows, and is no
/// focus stop: Tab goes from the marker to the track, as on a row without one.
#[test]
fn a_slider_s_warning_is_its_description_and_no_focus_stop() {
    let mut harness = harness()
        .with_size(egui::vec2(320.0, 100.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui(|ui| {
            for (label, warning) in [
                ("Shoulder power", Some("Lost its S shape.")),
                ("Toe power", None),
            ] {
                SliderRow::new(label, 3.3, 0.0..=10.0)
                    .decimals(2)
                    .warning(warning)
                    .show(ui);
            }
        });
    harness.run();
    let shoulder = harness.get_by_role_and_label(Role::Slider, "Shoulder power");
    assert_eq!(
        shoulder.accesskit_node().description().as_deref(),
        Some("Lost its S shape.")
    );
    let toe = harness.get_by_role_and_label(Role::Slider, "Toe power");
    assert_eq!(toe.accesskit_node().description(), None);
    // The two values end at the same x, the sign's place kept on the row without it.
    assert_eq!(shoulder.rect().right(), toe.rect().right());
    let mut met = Vec::new();
    for _ in 0..4 {
        harness.key_press(Key::Tab);
        harness.run();
        let focused = harness.get_by(|node| node.is_focused());
        met.push(focused.accesskit_node().role());
    }
    assert!(!met.contains(&Role::Image), "{met:?}");
    // Heard first, before the promise.
    let mut harness = apertrust_ui::testing::harness()
        .with_size(egui::vec2(320.0, 60.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui(|ui| {
            SliderRow::new("Toe power", 1.5, 0.0..=10.0)
                .promise("Contrast in shadows.")
                .warning(Some("Lost its S shape."))
                .show(ui);
        });
    harness.run();
    let toe = harness.get_by_role_and_label(Role::Slider, "Toe power");
    assert_eq!(
        toe.accesskit_node().description().as_deref(),
        Some("Lost its S shape.\nContrast in shadows.")
    );
}

/// The gallery's menu button with its menu open, in the dark theme.
#[test]
fn the_line_row_s_menu_open() {
    let mut harness = harness()
        .with_size(egui::vec2(330.0, 300.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui_state(
            |ui, gallery: &mut Gallery| {
                let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
                ui.painter()
                    .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                egui::Frame::new()
                    .inner_margin(12.0)
                    .show(ui, |ui| gallery.show_line_rows(ui));
            },
            Gallery::new(Builtin::Dark),
        );
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Reset primaries")
        .click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Reset primaries")
            .is_some()
    );
    harness.snapshot("line-row-menu-dark");
}

/// A choice row ending with one action between two states, drawn with an icon of each
/// (`EndItem::Either`), as Crop's frame's way up, and what it reported.
struct Either {
    on: Option<bool>,
    enabled: bool,
    pressed: Vec<ChoiceAction>,
}

/// Its harness, the state `on`, a press turning it to the other state, as a tool's action.
fn either(on: Option<bool>, enabled: bool) -> Harness<'static, Either> {
    let mut harness = harness()
        .with_size(egui::vec2(360.0, 60.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui_state(
            |ui, either: &mut Either| {
                let action = Choice::new("Aspect", &["Freehand", "3:2"], 1)
                    .name("Aspect")
                    .end(vec![EndItem::Either {
                        icons: [Icon::Landscape, Icon::Portrait],
                        states: ["Landscape", "Portrait"],
                        name: "Flip crop orientation",
                        promise: None,
                        on: either.on,
                        enabled: either.enabled,
                    }])
                    .show(ui);
                if let Some(action) = action {
                    if matches!(action, ChoiceAction::End(0, EndAction::Pressed)) {
                        either.on = Some(either.on != Some(true));
                    }
                    either.pressed.push(action);
                }
            },
            Either {
                on,
                enabled,
                pressed: Vec::new(),
            },
        );
    harness.run();
    harness
}

/// The button is drawn with the icon of the state the values are in, the first's where
/// they are in neither.
#[test]
fn the_button_shows_the_state_s_icon() {
    let drawn = |on| either(on, true).render().expect("rendered");
    let (first, second, neither) = (drawn(Some(false)), drawn(Some(true)), drawn(None));
    assert_ne!(first.as_raw(), second.as_raw());
    assert_eq!(first.as_raw(), neither.as_raw());
}

/// A press runs the action whatever the state, and none while the action is disabled.
#[test]
fn a_press_runs_the_action_in_either_state() {
    let pressed = ChoiceAction::End(0, EndAction::Pressed);
    let mut harness = either(Some(false), true);
    harness
        .get_by_role_and_label(Role::Button, "Landscape")
        .click();
    harness.run();
    assert_eq!(harness.state().on, Some(true));
    harness
        .get_by_role_and_label(Role::Button, "Portrait")
        .click();
    harness.run();
    assert_eq!(harness.state().pressed, [pressed.clone(), pressed]);
    let mut disabled = either(Some(false), false);
    disabled
        .get_by_role_and_label(Role::Button, "Landscape")
        .click();
    disabled.run();
    assert!(disabled.state().pressed.is_empty());
}

/// Screen readers hear a plain button named by the state's words, the first's where the
/// values are in neither, the action's words its description.
#[test]
fn the_button_is_named_by_its_state() {
    for (on, name, other) in [
        (Some(false), "Landscape", "Portrait"),
        (Some(true), "Portrait", "Landscape"),
        (None, "Landscape", "Portrait"),
    ] {
        let harness = either(on, true);
        let button = harness.get_by_role_and_label(Role::Button, name);
        let description = button.accesskit_node().description();
        assert_eq!(description.as_deref(), Some("Flip crop orientation"));
        assert!(harness.query_by_label(other).is_none(), "{on:?}");
        assert!(harness.query_by_role(Role::RadioButton).is_none());
    }
}

/// A warning start that is live is a live region said assertively as it appears, with no end
/// item to take room; one that is not has no live property, as White Balance's.
#[test]
fn a_live_warning_start_is_an_assertive_live_region_and_another_is_not() {
    for (live, said) in [(true, Some(Live::Assertive)), (false, None)] {
        let mut harness = harness()
            .with_size(egui::vec2(296.0, 40.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
            .build_ui(move |ui| {
                LineRow::new(
                    LineStart::Warning {
                        text: "Lens not detected: choose it from the list",
                        tip: "The photo's metadata doesn't name its lens.",
                        live,
                    },
                    Vec::new(),
                )
                .show(ui);
            });
        harness.run();
        let warning = harness.get_by_label("Lens not detected: choose it from the list");
        assert_eq!(warning.accesskit_node().data().live(), said, "live {live}");
        assert_eq!(
            warning.accesskit_node().description().as_deref(),
            Some("The photo's metadata doesn't name its lens.")
        );
    }
}

/// A warning at a line's start is the warning row's words, its explanation the description
/// screen readers hear, before its end item, whose press the line reports.
#[test]
fn a_warning_start_says_its_words_before_its_end_item() {
    let mut harness = harness()
        .with_size(egui::vec2(296.0, 40.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
        .build_ui_state(
            |ui, pressed: &mut Vec<LineAction>| {
                let line = LineRow::new(
                    LineStart::Warning {
                        text: "White balance applied twice",
                        tip: "These coefficients already balance the photo.",
                        live: false,
                    },
                    vec![EndItem::Text {
                        label: "Fix",
                        name: "Fix white balance",
                        promise: None,
                        enabled: true,
                    }],
                )
                .show(ui);
                pressed.extend(line);
            },
            Vec::new(),
        );
    harness.run();
    let warning = harness.get_by_label("White balance applied twice");
    assert_eq!(
        warning.accesskit_node().description().as_deref(),
        Some("These coefficients already balance the photo.")
    );
    let fix = harness.get_by_role_and_label(Role::Button, "Fix white balance");
    assert!(warning.rect().max.x <= fix.rect().min.x);
    fix.click();
    harness.run();
    assert_eq!(
        harness.state().as_slice(),
        [LineAction::End(0, EndAction::Pressed)]
    );
}

/// A spread line (`LineStart::Spread`) draws each picker after its label: the first label at
/// the line's left edge, the last button at its right, the gaps between the three equal at
/// any width, and a press on each reports its index.
#[test]
fn a_spread_line_puts_each_picker_after_its_label_across_the_line() {
    for width in [296.0, 400.0] {
        let mut harness = harness()
            .with_size(egui::vec2(width, 40.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::builtin(Builtin::Dark)))
            .build_ui_state(
                |ui, pressed: &mut Vec<LineAction>| {
                    let names = ["Pick black", "Pick grey", "Pick white"];
                    let line = LineRow::new(
                        LineStart::Spread(vec!["Black", "Grey", "White"]),
                        names
                            .iter()
                            .map(|name| EndItem::Picker(PickerButton::new(name, false)))
                            .collect(),
                    )
                    .show(ui);
                    pressed.extend(line);
                },
                Vec::new(),
            );
        harness.run();
        let words = ["Black", "Grey", "White"].map(|word| harness.get_by_label(word).rect());
        let buttons = ["Pick black", "Pick grey", "Pick white"]
            .map(|name| harness.get_by_role_and_label(Role::Button, name).rect());
        let row = harness.get_by_label("Black").rect().left();
        assert!(
            row < 12.0,
            "{width}: the first word at the line's left edge"
        );
        for (word, button) in words.iter().zip(&buttons) {
            assert!(word.right() <= button.left() + 0.5, "{width}");
        }
        assert!(
            (buttons[2].right() - (width - row)).abs() < 1.0,
            "{width}: {} against {}",
            buttons[2].right(),
            width - row
        );
        let gaps = [
            words[1].left() - buttons[0].right(),
            words[2].left() - buttons[1].right(),
        ];
        assert!((gaps[0] - gaps[1]).abs() < 1.5, "{width}: {gaps:?}");
        for (index, name) in ["Pick black", "Pick grey", "Pick white"]
            .into_iter()
            .enumerate()
        {
            harness.get_by_role_and_label(Role::Button, name).click();
            harness.run();
            assert_eq!(
                harness.state().last(),
                Some(&LineAction::End(
                    index,
                    EndAction::Picker(PickerAction::On { area: false })
                )),
                "{width}: {name}"
            );
        }
    }
}
