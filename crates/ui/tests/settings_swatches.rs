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

//! The Settings dialog's swatches (`docs/gui.md`, The Settings dialog): an opaque colour as
//! the accent's row chooses it, the theme's own as the default's swatch first, a swatch's
//! click or keys, or a hex typed, the warning button while what is typed is no colour, in
//! Standard and Touch modes, read through AccessKit.

use apertrust_ui::components::settings::{Picked, SettingRow, Swatch, Swatches};
use apertrust_ui::testing::harness;
use apertrust_ui::theme::OFFERED_ACCENTS;
use apertrust_ui::{Builtin, Locale, Mode, Theme, Translator, install};
use egui::accesskit::{Role, Toggled};
use egui::{Color32, Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// The dark theme's own accent, the default's swatch's.
const AMBER: Color32 = Color32::from_rgb(0xDC, 0x70, 0x28);
const BLUE: Color32 = OFFERED_ACCENTS[0].1;
const TEAL: Color32 = OFFERED_ACCENTS[1].1;

/// The default's swatch, the theme's own.
const DEFAULT: Swatch<'static> = Swatch {
    colour: AMBER,
    name: "Theme default",
};

/// The accents Settings offers besides the theme's own, named in English.
const SWATCHES: [Swatch<'static>; 5] = [
    Swatch {
        colour: OFFERED_ACCENTS[0].1,
        name: "Blue",
    },
    Swatch {
        colour: OFFERED_ACCENTS[1].1,
        name: "Teal",
    },
    Swatch {
        colour: OFFERED_ACCENTS[2].1,
        name: "Green",
    },
    Swatch {
        colour: OFFERED_ACCENTS[3].1,
        name: "Purple",
    },
    Swatch {
        colour: OFFERED_ACCENTS[4].1,
        name: "Rose",
    },
];

const NAME: &str = "Accent colour";

/// The colour chosen, none for the theme's own, and what the swatches chose, in order.
struct State {
    accent: Option<Color32>,
    picked: Vec<Picked>,
}

/// The swatches over `state`, the theme's own amber the default, and a button after them.
fn show(ui: &mut egui::Ui, state: &mut State) {
    let shown = state.accent.unwrap_or(AMBER);
    let picked = Swatches::new("accent", NAME, shown, &SWATCHES)
        .with_default(DEFAULT, state.accent.is_none())
        .show(ui);
    if let Some(picked) = picked {
        state.accent = match picked {
            Picked::Colour(colour) => Some(colour),
            Picked::Default => None,
        };
        state.picked.push(picked);
    }
    let _ = ui.button("After");
}

/// The swatches in a column `width` points wide in `mode`, over `accent`.
fn swatches_over(mode: Mode, width: f32, accent: Option<Color32>) -> Harness<'static, State> {
    let mut harness = harness()
        .with_size(vec2(width + 20.0, 140.0))
        .with_context_setup(move |ctx| {
            install(ctx, Theme::builtin(Builtin::Dark));
            apertrust_ui::set_mode(ctx, mode);
        })
        .build_ui_state(
            move |ui, state: &mut State| {
                ui.set_width(width);
                show(ui, state);
            },
            State {
                accent,
                picked: Vec::new(),
            },
        );
    harness.run();
    harness
}

/// The swatches in a column `width` points wide in `mode`, none chosen.
fn swatches(mode: Mode, width: f32) -> Harness<'static, State> {
    swatches_over(mode, width, None)
}

fn selected(harness: &Harness<'_, State>, name: &str) -> Option<Toggled> {
    harness
        .get_by_role_and_label(Role::RadioButton, name)
        .accesskit_node()
        .toggled()
}

/// What the hex field holds.
fn hex(harness: &Harness<'_, State>) -> String {
    let field = harness.get_by_role_and_label(Role::TextInput, NAME);
    field
        .accesskit_node()
        .value()
        .unwrap_or_default()
        .to_owned()
}

/// Puts `text` in place of what the hex field holds, leaving it focused.
fn type_hex(harness: &mut Harness<'_, State>, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, NAME).click();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, NAME)
        .type_text(text);
    harness.run();
}

/// Types `text` in the hex field and leaves it.
fn type_and_leave(harness: &mut Harness<'_, State>, text: &str) {
    type_hex(harness, text);
    harness.get_by_label("After").click();
    harness.run();
}

/// The warning's words, as the field's warning button is named.
fn warning() -> String {
    Translator::new(Locale::EnGb).text("settings-colour-invalid")
}

/// Whether the warning button shows.
fn warns(harness: &Harness<'_, State>) -> bool {
    (harness.query_by_role_and_label(Role::Button, &warning())).is_some()
}

/// The default's swatch first, checked while none is chosen, then the fixed ones, each
/// checked only while its colour is chosen; a click or Space chooses one, the default's
/// asking for the default; each one's hex its description.
#[test]
fn each_swatch_is_a_radio_button_a_click_or_space_chooses_it() {
    let mut harness = swatches(Mode::Standard, 260.0);
    let group = harness.get_by_role_and_label(Role::RadioGroup, NAME);
    assert_eq!(
        group.query_all_by_role(Role::RadioButton).count(),
        SWATCHES.len() + 1
    );
    let default = harness.get_by_role_and_label(Role::RadioButton, "Theme default");
    assert_eq!(
        default.accesskit_node().description().as_deref(),
        Some("#DC7028")
    );
    assert_eq!(selected(&harness, "Theme default"), Some(Toggled::True));
    assert_eq!(selected(&harness, "Blue"), Some(Toggled::False));
    assert_eq!(hex(&harness), "#DC7028");
    harness
        .get_by_role_and_label(Role::RadioButton, "Blue")
        .click();
    harness.run();
    assert_eq!(harness.state().picked, [Picked::Colour(BLUE)]);
    assert_eq!(selected(&harness, "Blue"), Some(Toggled::True));
    assert_eq!(selected(&harness, "Theme default"), Some(Toggled::False));
    assert_eq!(hex(&harness), "#4C94EC");
    // The keys: Tab from one swatch to the next, Space choosing it.
    harness
        .get_by_role_and_label(Role::RadioButton, "Blue")
        .focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(harness.state().picked[1], Picked::Colour(TEAL));
    // The swatch chosen already chooses nothing again.
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().picked.len(), 2);
    // The default's swatch asks for the default.
    harness
        .get_by_role_and_label(Role::RadioButton, "Theme default")
        .click();
    harness.run();
    assert_eq!(harness.state().picked[2], Picked::Default);
    assert_eq!(selected(&harness, "Theme default"), Some(Toggled::True));
    assert_eq!(hex(&harness), "#DC7028");
    // Tab follows the line: from the field, first on it, to the first swatch.
    harness.get_by_role_and_label(Role::TextInput, NAME).focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::RadioButton, "Theme default")
            .is_focused()
    );
}

/// A fixed swatch chosen is checked, the default's not; the theme's own colour chosen as
/// a colour of its own checks none.
#[test]
fn a_colour_chosen_checks_its_swatch_not_the_default_s() {
    let harness = swatches_over(Mode::Standard, 260.0, Some(BLUE));
    assert_eq!(selected(&harness, "Blue"), Some(Toggled::True));
    assert_eq!(selected(&harness, "Theme default"), Some(Toggled::False));
    let harness = swatches_over(Mode::Standard, 260.0, Some(AMBER));
    for swatch in std::iter::once(&DEFAULT).chain(&SWATCHES) {
        assert_eq!(selected(&harness, swatch.name), Some(Toggled::False));
    }
}

#[test]
fn a_hex_typed_is_chosen_once_it_reads_and_written_upper_case_once_left() {
    let mut harness = swatches(Mode::Standard, 260.0);
    type_hex(&mut harness, "#00a8a2");
    assert_eq!(harness.state().picked, [Picked::Colour(TEAL)]);
    assert_eq!(selected(&harness, "Teal"), Some(Toggled::True));
    // As typed while it is typed in, as the theme files write it once it is left.
    assert_eq!(hex(&harness), "#00a8a2");
    harness.get_by_label("After").click();
    harness.run();
    assert_eq!(hex(&harness), "#00A8A2");
    assert!(!warns(&harness));
}

/// The theme's own hex typed while the default stands chooses it, pinned as a colour of
/// its own.
#[test]
fn the_theme_s_own_hex_typed_pins_it() {
    let mut harness = swatches(Mode::Standard, 260.0);
    type_and_leave(&mut harness, "#dc7028");
    assert_eq!(harness.state().picked, [Picked::Colour(AMBER)]);
    assert_eq!(harness.state().accent, Some(AMBER));
    assert_eq!(selected(&harness, "Theme default"), Some(Toggled::False));
}

/// A hex only begun says nothing while it is typed, and warns once the field is left; one
/// no letters make a colour of warns at once. Either way the colour stays as it was, and a
/// swatch chosen puts its own hex in the field, the warning gone.
#[test]
fn a_hex_that_is_no_colour_warns_and_changes_nothing() {
    let mut harness = swatches(Mode::Standard, 260.0);
    type_hex(&mut harness, "#12");
    assert!(!warns(&harness));
    harness.get_by_label("After").click();
    harness.run();
    let warning = warning();
    let button = harness.get_by_role_and_label(Role::Button, &warning);
    // Beside the field, which leaves it the room.
    let field = harness.get_by_role_and_label(Role::TextInput, NAME).rect();
    assert!(button.rect().left() >= field.right(), "{field:?}");
    assert_eq!(hex(&harness), "#12");
    type_hex(&mut harness, "#GG");
    assert!(warns(&harness));
    assert!(harness.state().picked.is_empty());
    assert_eq!(harness.state().accent, None);
    harness
        .get_by_role_and_label(Role::RadioButton, "Blue")
        .click();
    harness.run();
    assert_eq!(hex(&harness), "#4C94EC");
    assert!(!warns(&harness));
}

/// A press on the swatch checked already drops what was typed, choosing nothing again.
#[test]
fn the_checked_swatch_pressed_drops_what_was_typed() {
    let mut harness = swatches_over(Mode::Standard, 260.0, Some(BLUE));
    type_and_leave(&mut harness, "#GG");
    assert!(warns(&harness));
    harness
        .get_by_role_and_label(Role::RadioButton, "Blue")
        .click();
    harness.run();
    assert!(harness.state().picked.is_empty());
    assert_eq!(hex(&harness), "#4C94EC");
    assert!(!warns(&harness));
}

/// A reset from outside, as the row's changed mark makes, the default standing again,
/// drops what was typed though the colour shown is the same: the theme's own chosen, then
/// reset.
#[test]
fn a_reset_drops_what_was_typed_though_the_colour_is_the_same() {
    let mut harness = swatches_over(Mode::Standard, 260.0, Some(AMBER));
    type_and_leave(&mut harness, "#12");
    assert!(warns(&harness));
    harness.state_mut().accent = None;
    harness.run();
    assert_eq!(hex(&harness), "#DC7028");
    assert!(!warns(&harness));
}

/// Escape in the field puts the colour's own hex back.
#[test]
fn escape_puts_the_colour_s_hex_back() {
    let mut harness = swatches(Mode::Standard, 260.0);
    type_hex(&mut harness, "#12");
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(hex(&harness), "#DC7028");
    assert!(!warns(&harness));
}

/// The hex field first, then the six swatches, a box high (24 points, 44 in Touch mode) and
/// 4 points apart: on one line in the 260 points of Standard mode, the last at the column's
/// end; on a second line under the field, from its start, where the column leaves the field
/// less than its hex needs, as the 320 of Touch mode and a Standard column of 200.
#[test]
fn the_swatches_follow_the_field_on_one_line_or_go_under_it_where_the_column_is_narrow() {
    for (mode, column, side, wrapped) in [
        (Mode::Standard, 260.0, 24.0, false),
        (Mode::Standard, 200.0, 24.0, true),
        (Mode::Touch, 320.0, 44.0, true),
    ] {
        let harness = swatches(mode, column);
        let rects: Vec<egui::Rect> = std::iter::once(&DEFAULT)
            .chain(&SWATCHES)
            .map(|swatch| (harness.get_by_role_and_label(Role::RadioButton, swatch.name)).rect())
            .collect();
        let field = harness.get_by_role_and_label(Role::TextInput, NAME).rect();
        let case = format!("{mode:?} {column}");
        assert_eq!(field.height(), side, "{case}");
        for rect in &rects {
            assert_eq!(rect.size(), vec2(side, side), "{case}: {rect:?}");
        }
        for pair in rects.windows(2) {
            let gap = pair[1].left() - pair[0].right();
            assert!((gap - 4.0).abs() < 0.01, "{case}: {gap}");
            assert_eq!(pair[0].top(), pair[1].top(), "{case}");
        }
        if wrapped {
            // Under the field, from its start, which takes the line whole.
            assert!((field.width() - column).abs() < 0.01, "{case}: {field:?}");
            assert_eq!(rects[0].left(), field.left(), "{case}");
            assert!(
                (rects[0].top() - field.bottom() - 4.0).abs() < 0.01,
                "{case}"
            );
            assert!(rects[5].right() <= field.right(), "{case}");
        } else {
            assert_eq!(field.left() + column, rects[5].right(), "{case}");
            assert!(
                (rects[0].center().y - field.center().y).abs() < 0.01,
                "{case}"
            );
            assert!(rects[0].left() >= field.right() + 4.0, "{case}");
            // Room for `#RRGGBB` after its square.
            assert!(field.width() >= 80.0, "{case}: {field:?}");
        }
    }
}

/// The row in the dark and light themes and in Touch mode, none chosen with the check on
/// the default's or a swatch chosen, and a hex typed that is no colour, its warning beside
/// the field.
#[test]
fn the_swatches_look() {
    let mut results = egui_kittest::SnapshotResults::new();
    let cases = [
        (
            "settings-swatches-dark",
            Builtin::Dark,
            Mode::Standard,
            None,
            false,
        ),
        (
            "settings-swatches-light",
            Builtin::Light,
            Mode::Standard,
            Some(TEAL),
            false,
        ),
        (
            "settings-swatches-touch",
            Builtin::Dark,
            Mode::Touch,
            Some(TEAL),
            false,
        ),
        (
            "settings-swatches-warning-dark",
            Builtin::Dark,
            Mode::Standard,
            None,
            true,
        ),
        (
            "settings-swatches-warning-touch",
            Builtin::Dark,
            Mode::Touch,
            None,
            true,
        ),
    ];
    for (name, which, mode, accent, warn) in cases {
        let (column, height) = match mode {
            Mode::Touch => (320.0, 200.0),
            _ => (260.0, 100.0),
        };
        let mut harness = harness()
            .with_size(vec2(column + 40.0, height))
            .with_context_setup(move |ctx| {
                install(ctx, Theme::builtin(which));
                apertrust_ui::set_mode(ctx, mode);
            })
            .build_ui_state(
                move |ui, state: &mut State| {
                    let panel = apertrust_ui::theme(ui.ctx()).colors.panel;
                    ui.painter()
                        .rect_filled(ui.ctx().content_rect(), 0.0, panel);
                    egui::Frame::new().inner_margin(20.0).show(ui, |ui| {
                        ui.set_width(column);
                        show(ui, state);
                    });
                },
                State {
                    accent,
                    picked: Vec::new(),
                },
            );
        harness.run();
        if warn {
            type_and_leave(&mut harness, "#GG");
        }
        harness.snapshot(name);
        results.extend_harness(&mut harness);
    }
    results.unwrap();
}

/// In a settings row, the control keeps the theme's column, 260 points, 320 in Touch mode,
/// and the swatches are squares as high as the field in either mode: one line in Standard
/// mode, a second under the field in Touch mode.
#[test]
fn in_a_row_the_column_is_the_theme_s_and_the_swatches_are_as_high_as_the_field() {
    for (mode, column, side) in [(Mode::Standard, 260.0, 24.0), (Mode::Touch, 320.0, 44.0)] {
        let mut harness = harness()
            .with_size(vec2(760.0, 220.0))
            .with_context_setup(move |ctx| {
                install(ctx, Theme::builtin(Builtin::Dark));
                apertrust_ui::set_mode(ctx, mode);
            })
            .build_ui_state(
                |ui, state: &mut State| {
                    SettingRow::new("accent", NAME).show(ui, |ui| show(ui, state));
                },
                State {
                    accent: None,
                    picked: Vec::new(),
                },
            );
        harness.run();
        let field = harness.get_by_role_and_label(Role::TextInput, NAME).rect();
        assert_eq!(field.height(), side, "{mode:?}");
        let rects: Vec<egui::Rect> = std::iter::once(&DEFAULT)
            .chain(&SWATCHES)
            .map(|swatch| {
                harness
                    .get_by_role_and_label(Role::RadioButton, swatch.name)
                    .rect()
            })
            .collect();
        for rect in &rects {
            assert_eq!(rect.size(), vec2(side, side), "{mode:?}: {rect:?}");
        }
        if mode == Mode::Touch {
            // A second line, under the field, which takes the column whole.
            assert_eq!(field.width(), column, "{mode:?}");
            assert_eq!(rects[0].left(), field.left(), "{mode:?}");
            assert!((rects[0].top() - field.bottom() - 4.0).abs() < 0.01);
        } else {
            // One line, the swatches ending the column.
            assert_eq!(field.left() + column, rects[5].right(), "{mode:?}");
            assert_eq!(rects[0].center().y, field.center().y, "{mode:?}");
        }
    }
}
