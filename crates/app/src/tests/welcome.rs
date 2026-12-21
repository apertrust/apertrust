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

//! The Welcome assistant in the app's frame (decision 155): when the start window shows
//! it, what each choice writes, its keys, and what ends it.

use egui::accesskit::AriaCurrent;
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;

use super::benches::bench_welcoming;
use super::*;
use crate::testing::settings::Folder;

/// The state file as the app has kept it by now.
fn state(harness: &mut Harness<'_, Bench>, folder: &Folder) -> String {
    harness.state_mut().shell.recents.flush();
    std::fs::read_to_string(folder.0.join("state.toml")).unwrap_or_default()
}

fn shows_welcome(harness: &Harness<'_, Bench>) -> bool {
    harness
        .query_by_role_and_label(Role::Dialog, "Welcome to Apertrust")
        .is_some()
}

/// The step the assistant shows, as screen readers hear it.
fn step(harness: &Harness<'_, Bench>) -> String {
    let current: Vec<String> = harness
        .get_all_by_role(Role::ListItem)
        .filter(|item| item.accesskit_node().data().aria_current() == Some(AriaCurrent::Step))
        .filter_map(|item| item.accesskit_node().label())
        .collect();
    assert_eq!(current.len(), 1, "{current:?}");
    current[0].clone()
}

fn click(harness: &mut Harness<'_, Bench>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// `settings.toml` as the keeper has written it by now: once a test, for its flush ends the
/// writer.
fn settings_text(harness: &mut Harness<'_, Bench>, folder: &Folder) -> String {
    harness.state_mut().keeper.flush();
    std::fs::read_to_string(folder.settings()).unwrap_or_default()
}

/// A new user data folder, with neither `settings.toml` nor `state.toml`, shows Welcome on
/// its first page, and keeps that page, so a start that does not end it comes back to it.
#[test]
fn a_new_folder_shows_welcome_on_its_first_page() {
    let folder = Folder::new("welcome-new");
    let mut harness = bench_welcoming(&folder);
    assert!(shows_welcome(&harness));
    assert_eq!(step(&harness), "Language");
    assert!(state(&mut harness, &folder).contains("step = \"language\""));
}

/// A folder that has a `settings.toml` and no record is a person updating: no Welcome, and
/// the record says it is done, so it never shows later.
#[test]
fn a_folder_with_settings_never_shows_welcome_and_is_marked_done() {
    let folder = Folder::new("welcome-settings");
    std::fs::write(folder.settings(), "theme = \"light\"\n").expect("written");
    let mut harness = bench_welcoming(&folder);
    assert!(!shows_welcome(&harness));
    harness.get_by_role_and_label(Role::ListBox, "Recents");
    assert!(state(&mut harness, &folder).contains("done = true"));
}

/// A start that ended before Welcome did comes back to the page it was on.
#[test]
fn an_unfinished_welcome_reopens_on_its_page() {
    let folder = Folder::new("welcome-resumes");
    std::fs::write(
        folder.0.join("state.toml"),
        "[welcome]\nstep = \"import\"\n",
    )
    .expect("written");
    let harness = bench_welcoming(&folder);
    assert!(shows_welcome(&harness));
    assert_eq!(step(&harness), "Import");
    harness.get_by_role_and_label(Role::ListBox, "Subfolder");
}

/// Opening anything ends Welcome for good: the start window shows its recents, and the
/// record keeps `done`, not the page.
#[test]
fn opening_anything_ends_welcome() {
    let folder = Folder::new("welcome-opens");
    let mut harness = bench_welcoming(&folder);
    assert!(shows_welcome(&harness));
    harness.state().open_photo();
    harness.run();
    let text = state(&mut harness, &folder);
    assert!(text.contains("done = true"), "{text}");
    assert!(!text.contains("step"), "{text}");
    harness.state_mut().close();
    harness.run();
    assert!(!shows_welcome(&harness));
    harness.get_by_role_and_label(Role::ListBox, "Recents");
}

/// An open that fails, as the command line's may, leaves Welcome unfinished: the record
/// keeps its page, and once nothing is open the start window shows it again.
#[test]
fn an_open_that_fails_leaves_welcome_to_show_again() {
    let folder = Folder::new("welcome-open-fails");
    let mut harness = bench_welcoming(&folder);
    let app = &mut harness.state_mut().app;
    let session = &app.session;
    let photo = PathBuf::from(OPEN_PHOTO);
    crate::opening::open_listed(photo, &mut app.mirror, &mut |command| session.send(command));
    harness.run();
    assert!(
        !shows_welcome(&harness),
        "the start window waits for the open"
    );
    let open = harness.state().record.count();
    harness.state().queue(Event::Failed(SessionError::Open {
        open,
        error: Box::new(SessionError::NotAMosaic),
    }));
    harness.run();
    let text = state(&mut harness, &folder);
    assert!(!text.contains("done = true"), "{text}");
    harness.state_mut().close();
    harness.run();
    assert!(shows_welcome(&harness));
    assert_eq!(step(&harness), "Language");
}

/// Skip goes to Your photos, which the record keeps.
#[test]
fn skip_lands_on_your_photos() {
    let folder = Folder::new("welcome-skip");
    let mut harness = bench_welcoming(&folder);
    click(&mut harness, "Skip");
    assert_eq!(step(&harness), "Photos");
    assert!(harness.query_by_label("Skip").is_none());
    assert!(state(&mut harness, &folder).contains("step = \"photos\""));
}

/// Enter is Next, Escape is Skip and Alt+← is Back, in the app's frame, where the app's own
/// keys and the start window's are read too.
#[test]
fn enter_escape_and_alt_left_are_next_skip_and_back_in_the_frame() {
    let folder = Folder::new("welcome-keys");
    let mut harness = bench_welcoming(&folder);
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(step(&harness), "Editing");
    assert!(state(&mut harness, &folder).contains("step = \"editing\""));
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowLeft);
    harness.run();
    assert_eq!(step(&harness), "Language");
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(step(&harness), "Photos");
}

/// A choice on Language is written to `locale` as it is made, and the page shows in it.
#[test]
fn a_language_chosen_is_written() {
    let folder = Folder::new("welcome-language");
    let mut harness = bench_welcoming(&folder);
    click(&mut harness, "Polski");
    assert_eq!(harness.state().shell.locale, Locale::Pl);
    assert!(settings_text(&mut harness, &folder).contains("locale = \"pl\""));
    harness.get_by_label("Dalej");
}

/// Editing sets the workspace: darktable's Complete, the others' Essentials; Back keeps what
/// was chosen.
#[test]
fn an_editor_chosen_is_written_as_the_workspace() {
    let folder = Folder::new("welcome-editing");
    let mut harness = bench_welcoming(&folder);
    click(&mut harness, "Next");
    click(&mut harness, "Another raw editor");
    harness.run();
    assert_eq!(harness.state().shell.workspace.shown.id, "essentials");
    assert!(settings_text(&mut harness, &folder).contains("workspace = \"essentials\""));
    click(&mut harness, "darktable");
    harness.run();
    assert_eq!(harness.state().shell.workspace.shown.id, "complete");
    click(&mut harness, "Back");
    click(&mut harness, "Next");
    harness.get_by_role_and_label(Role::ListBox, "How do you edit now?");
    assert_eq!(harness.state().shell.workspace.shown.id, "complete");
}

/// Look writes the theme and the interface's size.
#[test]
fn a_theme_and_a_size_chosen_are_written() {
    let folder = Folder::new("welcome-look");
    std::fs::write(folder.0.join("state.toml"), "[welcome]\nstep = \"look\"\n").expect("written");
    let mut harness = bench_welcoming(&folder);
    click(&mut harness, "Light");
    assert_eq!(harness.state().shell.theme, Builtin::Light);
    click(&mut harness, "Larger");
    assert_eq!(harness.ctx.zoom_factor(), 1.25);
    let text = settings_text(&mut harness, &folder);
    assert!(text.contains("theme = \"light\""), "{text}");
    assert!(text.contains("scale = 1.25"), "{text}");
}

/// Import writes its subfolder, and its folder as it is typed.
#[test]
fn an_import_subfolder_and_folder_are_written() {
    let folder = Folder::new("welcome-import");
    std::fs::write(
        folder.0.join("state.toml"),
        "[welcome]\nstep = \"import\"\n",
    )
    .expect("written");
    let mut harness = bench_welcoming(&folder);
    click(&mut harness, "By year and month");
    let pattern = "$(YEAR)/$(YEAR)-$(MONTH)";
    assert_eq!(harness.state().shell.import.settings.subfolder, pattern);
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    harness
        .get_by_role(Role::TextInput)
        .type_text("/Volumes/Photos");
    harness.run();
    let kept = harness.state().shell.import.settings.default_folder.clone();
    assert!(kept.contains("/Volumes/Photos"), "{kept}");
    let text = settings_text(&mut harness, &folder);
    assert!(text.contains(pattern), "{text}");
    assert!(text.contains("/Volumes/Photos"), "{text}");
}

/// Import's Choose… opens Folder's chooser even where Places' ＋ asked one whose look
/// never came, its Import window closed first: never Add a Place's.
#[test]
fn import_s_choose_opens_folder_s_chooser_after_a_plus_left_unasked() {
    let folder = Folder::new("welcome-import-plus");
    std::fs::write(
        folder.0.join("state.toml"),
        "[welcome]\nstep = \"import\"\n",
    )
    .expect("written");
    let mut harness = bench_welcoming(&folder);
    harness.state_mut().shell.import.place = true;
    click(&mut harness, "Choose…");
    for _ in 0..200 {
        if !harness.state().stand.person().picks.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        harness.run();
    }
    let picks = harness.state().stand.person().picks.clone();
    assert_eq!(picks, [crate::dialogs::Pick::ImportFolder { place: false }]);
}

/// Updates comes after Import and before Your photos, with its two choices and neither
/// chosen until one is.
#[test]
fn updates_comes_after_import_with_two_choices_none_chosen() {
    let folder = Folder::new("welcome-updates");
    std::fs::write(
        folder.0.join("state.toml"),
        "[welcome]\nstep = \"import\"\n",
    )
    .expect("written");
    let mut harness = bench_welcoming(&folder);
    click(&mut harness, "Next");
    assert_eq!(step(&harness), "Updates");
    harness.get_by_role_and_label(Role::ListBox, "Updates");
    harness.get_by_label("Check for updates");
    harness.get_by_label("Don’t check");
    let chosen: Vec<_> = harness
        .get_all_by_role(Role::ListBoxOption)
        .filter(|row| row.accesskit_node().data().is_selected() == Some(true))
        .collect();
    assert!(chosen.is_empty());
    click(&mut harness, "Next");
    assert_eq!(step(&harness), "Photos");
}

/// Each choice on Updates is written to `updates.check` as it is made.
#[test]
fn an_updates_choice_is_written() {
    let folder = Folder::new("welcome-updates-write");
    std::fs::write(
        folder.0.join("state.toml"),
        "[welcome]\nstep = \"updates\"\n",
    )
    .expect("written");
    let mut harness = bench_welcoming(&folder);
    assert!(!harness.state().keeper.updates_check());
    click(&mut harness, "Check for updates");
    assert!(harness.state().keeper.updates_check());
    let text = settings_text(&mut harness, &folder);
    assert!(text.contains("check = true"), "{text}");
    click(&mut harness, "Don’t check");
    assert!(!harness.state().keeper.updates_check());
    let chosen = harness
        .get_all_by_role(Role::ListBoxOption)
        .filter(|row| row.accesskit_node().data().is_selected() == Some(true))
        .filter_map(|row| row.accesskit_node().label())
        .collect::<Vec<_>>();
    assert_eq!(chosen, ["Don’t check"]);
}

/// Skip, which passes Updates by, leaves the check off, and writes nothing for it.
#[test]
fn skip_leaves_updates_off() {
    let folder = Folder::new("welcome-updates-skip");
    let mut harness = bench_welcoming(&folder);
    click(&mut harness, "Skip");
    assert_eq!(step(&harness), "Photos");
    assert!(!harness.state().keeper.updates_check());
    let text = settings_text(&mut harness, &folder);
    assert!(!text.contains("updates"), "{text}");
}
