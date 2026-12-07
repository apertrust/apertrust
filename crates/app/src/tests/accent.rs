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
