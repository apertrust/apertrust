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

//! The accent chosen in place of the theme's (`accent`; `docs/gui.md`, The accent's
//! family): every window shows the palette made from it at the start and at each change,
//! from the theme as written, the background behind the photo kept on its own.

use super::*;
use apertrust_ui::{Background, chosen_theme};
use dialog_host::Output;
use settings::registry::ACCENT;
use settings_dialog::Change;

/// The accent the tests choose.
const BLUE: egui::Color32 = egui::Color32::from_rgb(0x2F, 0x80, 0xED);

/// The theme `which` as written, with `background` behind the photo and the accent's
/// family made from `accent`.
fn made(which: Builtin, background: Option<Background>, accent: Option<egui::Color32>) -> Theme {
    Theme::builtin(which)
        .with_background(background)
        .with_accent(accent)
}

/// The colours the main window shows.
fn shown(harness: &Harness<'_, Bench>) -> theme::Colors {
    chosen_theme(&harness.ctx).colors.clone()
}

/// The bench on the Mac with `settings`, its dialogs in `host`.
fn bench_of(settings: &Settings, host: &FakeHost) -> Harness<'static, Bench> {
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let size = egui::vec2(1200.0, 600.0);
    bench_on(
        OperatingSystem::Mac,
        settings,
        size,
        1.0,
        host.clone(),
        restart,
    )
}

/// Settings' changes, as its window hands them to the app, and a frame.
fn change_in_settings(harness: &mut Harness<'_, Bench>, changes: Vec<Change>) {
    let outputs = changes.into_iter().map(Output::Settings).collect();
    harness.state().host.0.borrow_mut().outputs = outputs;
    harness.run();
}

/// The accent the settings keep shows in the main window from its first frame, and in
/// Settings' own window as its Theme row changes, the theme as written with the accent's
/// family made from it; Light then, in the main window too. Its reset shows the theme's
/// own family again, and so does each theme switched to after it.
#[test]
fn the_accent_carries_across_themes_until_its_reset() {
    let host = FakeHost::on(OperatingSystem::Mac);
    let settings = Settings {
        accent: Some(BLUE),
        ..Settings::default()
    };
    let mut harness = bench_of(&settings, &host);
    let blue = Some(BLUE);
    assert_eq!(shown(&harness), made(Builtin::Dark, None, blue).colors);
    press_action(&mut harness, ActionId::SETTINGS);
    harness.run();
    let mut window = host.draw(OperatingSystem::Mac);
    window
        .get_by_role_and_label(Role::ComboBox, "Theme")
        .click();
    window.run_steps(12);
    window.get_by_label("Light").click();
    window.run_steps(12);
    let light = made(Builtin::Light, None, blue).colors;
    assert_eq!(chosen_theme(&window.ctx).colors, light);
    harness.run();
    let shell = &harness.state().shell;
    assert_eq!((shell.theme, shell.accent), (Builtin::Light, blue));
    assert_eq!(shown(&harness), light);
    // Reset, each theme's own family.
    change_in_settings(&mut harness, vec![Change::Reset("accent")]);
    assert_eq!(harness.state().shell.accent, None);
    assert_eq!(shown(&harness), Theme::builtin(Builtin::Light).colors);
    change_in_settings(&mut harness, vec![Change::Set("theme", "grey".into())]);
    assert_eq!(shown(&harness), Theme::builtin(Builtin::Grey).colors);
    // Chosen again, over the theme now shown.
    change_in_settings(&mut harness, vec![Change::Set("accent", "#2F80ED".into())]);
    assert_eq!(shown(&harness), made(Builtin::Grey, None, blue).colors);
}

/// A background chosen behind the photo while an accent is chosen keeps the accent's
/// family, and both carry across a change of theme.
#[test]
fn a_background_chosen_keeps_the_accent_chosen() {
    let host = FakeHost::on(OperatingSystem::Mac);
    let settings = Settings {
        accent: Some(BLUE),
        ..Settings::default()
    };
    let mut harness = bench_of(&settings, &host);
    let (white, blue) = (Some(Background::White), Some(BLUE));
    press_action(&mut harness, ActionId::BACKGROUND[5]);
    assert_eq!(harness.state().shell.viewer.background, white);
    assert_eq!(shown(&harness), made(Builtin::Dark, white, blue).colors);
    assert_eq!(shown(&harness).photo_surround, egui::Color32::WHITE);
    press_action(&mut harness, ActionId::SETTINGS);
    change_in_settings(&mut harness, vec![Change::Set("theme", "light".into())]);
    assert_eq!(shown(&harness), made(Builtin::Light, white, blue).colors);
}

/// The accent Settings chooses is in the file and in the next start's first frame; its
/// reset leaves none in the file, and the next start shows the theme's own.
#[test]
fn the_accent_and_its_reset_survive_a_restart() {
    let folder = crate::testing::settings::Folder::new("accent-restart");
    let mut harness = kept_bench(&folder);
    press_action(&mut harness, ActionId::SETTINGS);
    change_in_settings(&mut harness, vec![Change::Set("accent", "#2F80ED".into())]);
    harness.state_mut().keeper.flush();
    drop(harness);
    assert!(folder.text().contains("\naccent = \"#2F80ED\"\n"));
    let mut harness = kept_bench(&folder);
    assert_eq!(
        shown(&harness),
        made(Builtin::Dark, None, Some(BLUE)).colors
    );
    press_action(&mut harness, ActionId::SETTINGS);
    change_in_settings(&mut harness, vec![Change::Reset("accent")]);
    harness.state_mut().keeper.flush();
    drop(harness);
    assert!(!folder.text().contains("accent"), "{}", folder.text());
    let harness = kept_bench(&folder);
    assert_eq!(shown(&harness), Theme::builtin(Builtin::Dark).colors);
}

/// The accent the Settings window's Accent colour row offers as Teal, and the one its hex
/// field is typed, which none of its swatches is.
const TEAL: egui::Color32 = egui::Color32::from_rgb(0x00, 0xA8, 0xA2);
const PLUM: egui::Color32 = egui::Color32::from_rgb(0x8E, 0x45, 0x85);

/// The Accent colour row's name, as its swatches' group and its hex field are named.
const ACCENT_ROW: &str = "Accent colour";

/// Settings opened from the main window, on the Mac, its window drawn: General, where the
/// Accent colour row is.
fn settings_window(harness: &mut Harness<'_, Bench>, host: &FakeHost) -> Harness<'static> {
    press_action(harness, ActionId::SETTINGS);
    harness.run();
    host.draw(OperatingSystem::Mac)
}

/// What the Settings window and the main window each show, once the window's changes are
/// handed to the app.
fn both(harness: &mut Harness<'_, Bench>, window: &mut Harness<'_>) -> [theme::Colors; 2] {
    window.run_steps(4);
    harness.run();
    [chosen_theme(&window.ctx).colors.clone(), shown(harness)]
}

/// Puts `text` in place of what the accent's hex field holds, then leaves the field by Tab.
fn type_hex(window: &mut Harness<'_>, text: &str) {
    let field = || (Role::TextInput, ACCENT_ROW);
    window.get_by_role_and_label(field().0, field().1).click();
    window.run();
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    window.run();
    window
        .get_by_role_and_label(field().0, field().1)
        .type_text(text);
    window.run();
    window.key_press(Key::Tab);
    window.run();
}

/// The Accent colour row's swatch `name` in `window`: whether it is checked, and its hex,
/// its description.
fn swatch(window: &Harness<'_>, name: &str) -> (bool, String) {
    let node = window.get_by_role_and_label(Role::RadioButton, name);
    let node = node.accesskit_node();
    let on = node.toggled() == Some(Toggled::True);
    (on, node.description().unwrap_or_default().to_owned())
}

/// The Accent colour row's hex field in `window`.
fn field(window: &Harness<'_>) -> String {
    let node = window.get_by_role_and_label(Role::TextInput, ACCENT_ROW);
    node.accesskit_node().value().unwrap_or_default().to_owned()
}

/// The Accent colour row in Settings' window, through the real frame: Theme default, the
/// theme's own, checked while none is chosen; a swatch, Theme default again, a hex typed,
/// a hex that is no colour and the row's reset each show at once in Settings' own window
/// and in the main window, and are what the app keeps; a hex that is no colour warns
/// beside the field and changes neither.
#[test]
fn the_accent_chosen_in_settings_shows_in_both_windows() {
    let host = FakeHost::on(OperatingSystem::Mac);
    let mut harness = bench_of(&Settings::default(), &host);
    let mut window = settings_window(&mut harness, &host);
    let dark = Theme::builtin(Builtin::Dark).colors;
    // At the theme's own, Theme default, the dark theme's amber, is the one checked, and
    // the row has no reset.
    let default = "Theme default";
    assert_eq!(swatch(&window, default), (true, "#DC7028".to_owned()));
    assert!(!swatch(&window, "Teal").0);
    let reset = "Reset to theme default";
    assert!(window.query_by_label(reset).is_none());
    // A swatch.
    window
        .get_by_role_and_label(Role::RadioButton, "Teal")
        .click();
    let teal = made(Builtin::Dark, None, Some(TEAL)).colors;
    assert_eq!(both(&mut harness, &mut window), [teal.clone(), teal]);
    assert_eq!(harness.state().shell.accent, Some(TEAL));
    assert!(!swatch(&window, default).0);
    assert!(swatch(&window, "Teal").0);
    // Theme default: the setting gone, the theme's own in both.
    window
        .get_by_role_and_label(Role::RadioButton, default)
        .click();
    assert_eq!(
        both(&mut harness, &mut window),
        [dark.clone(), dark.clone()]
    );
    assert_eq!(harness.state().shell.accent, None);
    assert_eq!(harness.state().keeper.value(&ACCENT), None);
    assert!(swatch(&window, default).0);
    assert!(window.query_by_label(reset).is_none());
    // A hex typed, any opaque colour, in either case.
    type_hex(&mut window, "#8e4585");
    let plum = made(Builtin::Dark, None, Some(PLUM)).colors;
    assert_eq!(
        both(&mut harness, &mut window),
        [plum.clone(), plum.clone()]
    );
    assert_eq!(harness.state().shell.accent, Some(PLUM));
    // One that is no colour: the warning, and the accent as it was.
    type_hex(&mut window, "#8E45");
    let why = "Type a colour as #RRGGBB";
    assert!(window.query_by_role_and_label(Role::Button, why).is_some());
    assert_eq!(both(&mut harness, &mut window), [plum.clone(), plum]);
    assert_eq!(harness.state().shell.accent, Some(PLUM));
    // The reset, the row's changed mark: the theme's own in both.
    window.get_by_label(reset).click();
    assert_eq!(both(&mut harness, &mut window), [dark.clone(), dark]);
    assert_eq!(harness.state().shell.accent, None);
    assert!(window.query_by_role_and_label(Role::Button, why).is_none());
}

/// With no accent chosen, Theme default and the hex field follow the theme: Light chosen
/// in Settings' window shows Light's own accent in its first swatch, still checked, and in
/// the field, and no accent is chosen.
#[test]
fn theme_default_follows_the_theme_switched_to() {
    let host = FakeHost::on(OperatingSystem::Mac);
    let mut harness = bench_of(&Settings::default(), &host);
    let mut window = settings_window(&mut harness, &host);
    window
        .get_by_role_and_label(Role::ComboBox, "Theme")
        .click();
    window.run_steps(12);
    window.get_by_label("Light").click();
    window.run_steps(12);
    let light = Theme::builtin(Builtin::Light).colors;
    assert_eq!(both(&mut harness, &mut window), [light.clone(), light]);
    let own = "#D66A20".to_owned();
    assert_eq!(swatch(&window, "Theme default"), (true, own.clone()));
    assert_eq!(field(&window), own);
    assert_eq!(harness.state().shell.accent, None);
}

/// The theme's own accent chosen as an accent of its own is pinned, an accent chosen
/// still: Theme default is not checked, and the row keeps its reset, which takes it away.
#[test]
fn the_theme_s_own_accent_chosen_can_be_reset() {
    let host = FakeHost::on(OperatingSystem::Mac);
    let settings = Settings {
        accent: Some(egui::Color32::from_rgb(0xDC, 0x70, 0x28)),
        ..Settings::default()
    };
    let mut harness = bench_of(&settings, &host);
    let mut window = settings_window(&mut harness, &host);
    assert!(!swatch(&window, "Theme default").0);
    window.get_by_label("Reset to theme default").click();
    let dark = Theme::builtin(Builtin::Dark).colors;
    assert_eq!(both(&mut harness, &mut window), [dark.clone(), dark]);
    assert_eq!(harness.state().shell.accent, None);
    assert!(swatch(&window, "Theme default").0);
}

/// Settings inside the main window, in Touch mode, shares the main window's context: a hex
/// left half typed, its warning showing, goes as Settings closes, and Settings opened again
/// shows the accent's own hex with no warning.
#[test]
fn a_hex_left_half_typed_goes_with_settings_inside_the_main_window() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = bench_in(
        OperatingSystem::Nix,
        &settings,
        egui::vec2(1440.0, 900.0),
        1.0,
    );
    let why = "Type a colour as #RRGGBB";
    let field = |harness: &Harness<'_, Bench>| {
        let node = harness.get_by_role_and_label(Role::TextInput, ACCENT_ROW);
        node.accesskit_node().value().unwrap_or_default().to_owned()
    };
    press_action(&mut harness, ActionId::SETTINGS);
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, ACCENT_ROW)
        .click();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, ACCENT_ROW)
        .type_text("#12");
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(field(&harness), "#12");
    assert!(harness.query_by_role_and_label(Role::Button, why).is_some());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        harness.query_by_label(ACCENT_ROW).is_none(),
        "Settings closed"
    );
    press_action(&mut harness, ActionId::SETTINGS);
    harness.run();
    assert_eq!(field(&harness), "#DC7028");
    assert!(harness.query_by_role_and_label(Role::Button, why).is_none());
    assert_eq!(harness.state().shell.accent, None);
}
