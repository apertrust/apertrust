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

//! The Welcome assistant drawn in the start window: its pages, what each choice asks, its
//! keys and what screen readers hear.

use super::*;
use crate::start::{self, List, SIZE};
use apertrust_engine::session::library::SamplesFailure;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme};
use egui::accesskit::{Role, Toggled};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// The assistant as a test holds it: what the settings hold, which the pages show, and what
/// was asked.
struct Shown {
    assistant: Assistant,
    locale: Locale,
    theme: Builtin,
    scale: f32,
    folder: String,
    subfolder: String,
    samples_off: Option<String>,
    software: bool,
    asked: Vec<Asked>,
    /// A field drawn after the assistant, as a dialog's over the window is.
    field: Option<String>,
}

fn shown(page: Page) -> Shown {
    Shown {
        assistant: Assistant::at(page),
        locale: Locale::EnGb,
        theme: Builtin::Dark,
        scale: 1.0,
        folder: "$(PICTURES_FOLDER)/Apertrust".to_owned(),
        subfolder: String::new(),
        samples_off: None,
        software: false,
        asked: Vec::new(),
        field: None,
    }
}

fn on(page: Page) -> Harness<'static, Shown> {
    themed(Theme::default(), shown(page))
}

fn themed(theme: Theme, state: Shown) -> Harness<'static, Shown> {
    let mut harness = harness()
        .with_size(SIZE)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, theme.clone());
            apertrust_ui::set_locale(ctx, Locale::EnGb);
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            |ui, state: &mut Shown| {
                let current = Current {
                    locale: state.locale,
                    system: Locale::EnGb,
                    theme: state.theme,
                    scale: state.scale,
                    folder: &state.folder,
                    subfolder: &state.subfolder,
                    samples_off: state.samples_off.clone(),
                    files: true,
                    software: state.software,
                };
                let window = start::Shown {
                    home: None,
                    close: false,
                    keys: true,
                    version: "0.1.0+197~g9201df0",
                    files: true,
                };
                let assistant = Some((&mut state.assistant, current));
                let asked = start::show(ui, &[], &mut List::shown(), window, assistant);
                if let Some(text) = &mut state.field {
                    let name = ui.label("Find a setting").id;
                    ui.text_edit_singleline(text).labelled_by(name);
                }
                state
                    .asked
                    .extend(asked.into_iter().filter_map(|a| match a {
                        start::Asked::Welcome(asked) => Some(asked),
                        _ => None,
                    }));
            },
            state,
        );
    harness.run();
    harness
}

fn press(harness: &mut Harness<'_, Shown>, key: Key) {
    harness.key_press(key);
    harness.run();
}

fn click(harness: &mut Harness<'_, Shown>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// What was asked since the last look.
fn asked(harness: &mut Harness<'_, Shown>) -> Vec<Asked> {
    std::mem::take(&mut harness.state_mut().asked)
}

/// The names of the options of the list box named `label`, and which is chosen.
fn options(harness: &Harness<'_, Shown>) -> Vec<(String, bool)> {
    harness
        .get_all_by_role(Role::ListBoxOption)
        .filter_map(|row| {
            let node = row.accesskit_node();
            let chosen = node.data().is_selected() == Some(true);
            node.label().map(|name| (name, chosen))
        })
        .collect()
}

#[test]
fn welcome_in_the_dark_theme() {
    let mut harness = on(Page::Editing);
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.snapshot("welcome-dark");
}

#[test]
fn welcome_in_the_light_theme() {
    let mut harness = themed(Theme::builtin(Builtin::Light), shown(Page::Editing));
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.snapshot("welcome-light");
}

/// Look: the chosen theme's row on `accent`, its name in `text_on_accent` though it has
/// nothing under it.
#[test]
fn welcome_look_in_the_dark_theme() {
    let mut harness = on(Page::Look);
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.snapshot("welcome-look-dark");
}

/// Your photos with both of its lines: the download failed, and no graphics card was found.
#[test]
fn your_photos_with_its_failure_and_its_slow_line() {
    let mut state = shown(Page::Photos);
    state.assistant.failed = Some(Failed::Download);
    state.software = true;
    let mut harness = themed(Theme::default(), state);
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.snapshot("welcome-photos-lines-dark");
}

/// To screen readers a dialog named Welcome to Apertrust, holding the steps as a list that
/// marks the current one and says which are done, and each page's choices as a list box.
#[test]
fn screen_readers_hear_a_dialog_the_steps_and_the_choices() {
    let harness = on(Page::Look);
    harness.get_by_role_and_label(Role::Dialog, "Welcome to Apertrust");
    harness.get_by_role_and_label(Role::List, "Setup steps");
    let step = |name: &str| {
        let node = harness.get_by_role_and_label(Role::ListItem, name);
        let data = node.accesskit_node().data().clone();
        (
            data.aria_current() == Some(egui::accesskit::AriaCurrent::Step),
            data.description().map(str::to_owned),
        )
    };
    assert_eq!(step("Language"), (false, Some("Done".to_owned())));
    assert_eq!(step("Editing"), (false, Some("Done".to_owned())));
    assert_eq!(step("Look"), (true, None));
    assert_eq!(step("Import"), (false, None));
    assert_eq!(step("Photos"), (false, None));
    harness.get_by_role_and_label(Role::ListBox, "Theme");
    let themes = options(&harness);
    assert_eq!(themes.len(), 4, "{themes:?}");
    assert_eq!(themes.iter().filter(|(_, chosen)| *chosen).count(), 1);
    assert!(themes.contains(&("Dark".to_owned(), true)), "{themes:?}");
}

/// Next goes forward a page and asks for it to be kept, Back goes back and asks nothing,
/// Skip goes to the last page; the last page has neither Next nor Skip.
#[test]
fn next_back_and_skip_move_between_pages() {
    let mut harness = on(Page::Language);
    assert!(harness.query_by_label("Back").is_none());
    click(&mut harness, "Next");
    assert_eq!(harness.state().assistant.page(), Page::Editing);
    assert_eq!(asked(&mut harness), [Asked::Step(Page::Editing)]);
    click(&mut harness, "Back");
    assert_eq!(harness.state().assistant.page(), Page::Language);
    assert_eq!(asked(&mut harness), []);
    click(&mut harness, "Skip");
    assert_eq!(harness.state().assistant.page(), Page::Photos);
    assert_eq!(asked(&mut harness), [Asked::Step(Page::Photos)]);
    assert!(harness.query_by_label("Next").is_none());
    assert!(harness.query_by_label("Skip").is_none());
    click(&mut harness, "Back");
    assert_eq!(harness.state().assistant.page(), Page::Import);
}

/// Enter is Next, Escape Skip and Alt+← Back, but in a text field.
#[test]
fn enter_escape_and_alt_left_are_next_skip_and_back() {
    let mut harness = on(Page::Editing);
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().assistant.page(), Page::Look);
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowLeft);
    harness.run();
    assert_eq!(harness.state().assistant.page(), Page::Editing);
    press(&mut harness, Key::Escape);
    assert_eq!(harness.state().assistant.page(), Page::Photos);
    // Nothing further on the last page.
    press(&mut harness, Key::Escape);
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().assistant.page(), Page::Photos);
}

/// In the folder field Enter and Alt+← are the field's: the page stays.
#[test]
fn enter_and_alt_left_in_the_folder_field_stay_on_the_page() {
    let mut harness = on(Page::Import);
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().assistant.page(), Page::Import);
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowLeft);
    harness.run();
    assert_eq!(harness.state().assistant.page(), Page::Import);
}

/// Language: the system's language first and chosen, the rest by their own names; a press
/// asks for it, the arrow keys move the choice, and typing finds a name.
#[test]
fn language_lists_the_system_s_first_and_asks_for_a_choice() {
    let mut harness = on(Page::Language);
    let names = options(&harness);
    assert_eq!(names[0], ("English (UK)".to_owned(), true), "{names:?}");
    let own: Vec<&str> = names.iter().map(|(name, _)| name.as_str()).collect();
    assert!(own.contains(&"Українська"), "{own:?}");
    assert!(own.contains(&"Polski"), "{own:?}");
    click(&mut harness, "Polski");
    assert_eq!(asked(&mut harness), [Asked::Locale(Locale::Pl)]);
    // Chosen elsewhere, the list shows it.
    harness.state_mut().locale = Locale::Pl;
    harness.run();
    assert!(options(&harness).contains(&("Polski".to_owned(), true)));
    // Typing finds a name by its own first letters, case and spaces aside.
    harness.state_mut().locale = Locale::EnGb;
    harness.run();
    harness.get_by_label("English (UK)").focus();
    harness.run();
    harness.get_by_label("English (UK)").type_text("укр");
    harness.run();
    assert_eq!(asked(&mut harness), [Asked::Locale(Locale::Uk)]);
}

/// Typing in a field over the window, a dialog's, chooses no language.
#[test]
fn typing_in_a_field_over_the_window_chooses_no_language() {
    let mut state = shown(Page::Language);
    state.field = Some(String::new());
    let mut harness = themed(Theme::default(), state);
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    harness.get_by_role(Role::TextInput).type_text("p");
    harness.run();
    assert_eq!(harness.state().field.as_deref(), Some("p"));
    assert_eq!(asked(&mut harness), []);
}

/// A language clicked keeps the arrow keys, as one an arrow chose does.
#[test]
fn the_arrow_keys_go_on_from_a_language_clicked() {
    let mut harness = on(Page::Language);
    // The app takes the language in the frame it is asked for.
    harness.get_by_label("Polski").click();
    harness.step();
    assert_eq!(asked(&mut harness), [Asked::Locale(Locale::Pl)]);
    harness.state_mut().locale = Locale::Pl;
    harness.run();
    press(&mut harness, Key::ArrowUp);
    let asked = asked(&mut harness);
    assert!(
        matches!(asked.as_slice(), [Asked::Locale(l)] if *l != Locale::Pl),
        "{asked:?}"
    );
}

#[test]
fn the_arrow_keys_choose_a_language() {
    let mut harness = on(Page::Language);
    harness.get_by_label("English (UK)").focus();
    harness.run();
    press(&mut harness, Key::ArrowDown);
    let asked = asked(&mut harness);
    assert!(
        matches!(asked.as_slice(), [Asked::Locale(l)] if *l != Locale::EnGb),
        "{asked:?}"
    );
}

/// Editing: none chosen at first; darktable opens Complete, the others Essentials.
#[test]
fn an_editor_chosen_sets_the_workspace() {
    let mut harness = on(Page::Editing);
    assert!(options(&harness).iter().all(|(_, chosen)| !chosen));
    click(&mut harness, "darktable");
    assert_eq!(asked(&mut harness), [Asked::Workspace("complete")]);
    assert_eq!(harness.state().assistant.editing(), Some(Editor::Darktable));
    click(&mut harness, "Another raw editor");
    assert_eq!(asked(&mut harness), [Asked::Workspace("essentials")]);
    click(&mut harness, "New to raw editing");
    assert_eq!(asked(&mut harness), [Asked::Workspace("essentials")]);
    assert!(options(&harness).contains(&("New to raw editing".to_owned(), true)));
}

/// Look: a theme and an interface size, each asked for as it is chosen.
#[test]
fn a_theme_and_a_size_are_asked_for() {
    let mut harness = on(Page::Look);
    click(&mut harness, "Light");
    assert_eq!(asked(&mut harness), [Asked::Theme(Builtin::Light)]);
    click(&mut harness, "Larger");
    assert_eq!(asked(&mut harness), [Asked::Scale(1.25)]);
    click(&mut harness, "Smaller");
    assert_eq!(asked(&mut harness), [Asked::Scale(0.9)]);
}

/// A size of the person's own, set in Settings, is none of the three, so Normal asks too.
#[test]
fn a_size_of_its_own_chooses_none_of_the_three() {
    let mut state = shown(Page::Look);
    state.scale = 1.1;
    let mut harness = themed(Theme::default(), state);
    for size in ["Smaller", "Normal", "Larger"] {
        let node = harness.get_by_role_and_label(Role::RadioButton, size);
        let on = node.accesskit_node().toggled() == Some(Toggled::True);
        assert!(!on, "{size}");
    }
    click(&mut harness, "Normal");
    assert_eq!(asked(&mut harness), [Asked::Scale(1.0)]);
}

/// Import: the folder typed, Choose…, and each subfolder's pattern.
#[test]
fn the_import_folder_and_subfolder_are_asked_for() {
    let mut harness = on(Page::Import);
    click(&mut harness, "Choose…");
    assert_eq!(asked(&mut harness), [Asked::ChooseFolder]);
    let names = [
        "None",
        "By day",
        "By year and day",
        "By year and month",
        "By year and import name",
    ];
    for (name, (pattern, ..)) in names.into_iter().zip(SUBFOLDERS) {
        // The one that is chosen asks for nothing, so the settings hold another each time.
        harness.state_mut().subfolder = if pattern.is_empty() { "x" } else { "" }.to_owned();
        harness.run();
        click(&mut harness, name);
        assert_eq!(asked(&mut harness), [Asked::Subfolder(pattern)], "{name}");
    }
    let field = harness.get_by_role(Role::TextInput);
    field.focus();
    harness.run();
    harness
        .get_by_role(Role::TextInput)
        .type_text("/Volumes/Photos");
    harness.run();
    let typed = asked(&mut harness);
    assert!(
        typed
            .iter()
            .any(|a| matches!(a, Asked::Folder(f) if f.contains("/Volumes/Photos"))),
        "{typed:?}"
    );
}

/// Your photos: the samples, and a folder of the person's own; the samples off, with the
/// reason, where they cannot run.
#[test]
fn the_last_page_asks_for_the_samples_or_a_folder() {
    let mut harness = on(Page::Photos);
    click(&mut harness, "Download and Open");
    assert_eq!(asked(&mut harness), [Asked::Samples]);
    click(&mut harness, "Choose Folder…");
    assert_eq!(asked(&mut harness), [Asked::OwnFolder]);
    let mut off = shown(Page::Photos);
    off.samples_off = Some("No pictures folder".to_owned());
    let mut harness = themed(Theme::default(), off);
    click(&mut harness, "Download and Open");
    assert_eq!(asked(&mut harness), []);
}

/// A failed download says why in one line under Sample photos, as Failed words it, and its
/// button is Try Again, which asks for the samples again; A folder of my own stays as it
/// was.
#[test]
fn a_failed_download_is_one_line_under_the_samples_with_try_again() {
    for (failed, line) in [
        (
            Failed::Download,
            "Couldn’t download the sample photos. Check the internet connection.",
        ),
        (
            Failed::Save,
            "Couldn’t save the sample photos. Check the free space on this computer.",
        ),
    ] {
        let mut state = shown(Page::Photos);
        state.assistant.failed = Some(failed);
        let mut harness = themed(Theme::default(), state);
        harness.get_by_label(line);
        assert!(harness.query_by_label("Download and Open").is_none());
        click(&mut harness, "Try Again");
        assert_eq!(asked(&mut harness), [Asked::Samples]);
        click(&mut harness, "Choose Folder…");
        assert_eq!(asked(&mut harness), [Asked::OwnFolder]);
    }
}

/// Each way the download can fail is worded by what the person can do about it.
#[test]
fn the_failures_are_worded_as_the_connection_or_the_disk() {
    let file = SamplesFailure::File {
        path: "/Pictures/x".into(),
        reason: "disk full".to_owned(),
    };
    assert_eq!(Failed::of(&file), Failed::Save);
    for failure in [
        SamplesFailure::Connection,
        SamplesFailure::Status { status: 404 },
        SamplesFailure::Damaged,
        SamplesFailure::Release { number: 1 },
    ] {
        assert_eq!(Failed::of(&failure), Failed::Download, "{failure:?}");
    }
}

/// Your photos says editing will be slow where the engine opened a software renderer.
#[test]
fn a_software_renderer_is_said_above_the_foot() {
    let slow = "Editing will be slow: no graphics card was found.";
    let harness = on(Page::Photos);
    assert!(harness.query_by_label(slow).is_none());
    let mut state = shown(Page::Photos);
    state.software = true;
    let harness = themed(Theme::default(), state);
    harness.get_by_label(slow);
}
