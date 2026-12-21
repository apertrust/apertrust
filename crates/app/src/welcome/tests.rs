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
    workspace_off: Option<String>,
    software: bool,
    /// Touch mode, in which the assistant fills the window.
    touch: bool,
    /// Whether the person's files can be read: not on Android before All files access.
    files: bool,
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
        folder: "$(FOLDER.PICTURES)/Apertrust".to_owned(),
        subfolder: String::new(),
        samples_off: None,
        workspace_off: None,
        software: false,
        touch: false,
        files: true,
        asked: Vec::new(),
        field: None,
    }
}

fn on(page: Page) -> Harness<'static, Shown> {
    themed(Theme::default(), shown(page))
}

fn themed(theme: Theme, state: Shown) -> Harness<'static, Shown> {
    let touch = state.touch;
    let mut harness = harness()
        .with_size(SIZE)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, theme.clone());
            apertrust_ui::set_locale(ctx, Locale::EnGb);
            if touch {
                apertrust_ui::set_mode(ctx, apertrust_ui::Mode::Touch);
            }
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
                    workspace_off: state.workspace_off.clone(),
                    files: state.files,
                    software: state.software,
                };
                let window = start::Shown {
                    home: None,
                    close: false,
                    keys: true,
                    version: "0.1.0+197~g9201df0",
                    files: state.files,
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
                        // Standard's first column asks for it too, on Android.
                        start::Asked::AllowFiles => Some(Asked::AllowFiles),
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

/// Updates: its two rows, the one chosen on `accent`.
#[test]
fn welcome_updates_in_the_dark_theme() {
    let mut state = shown(Page::Updates);
    state.assistant.updates = Some(true);
    let mut harness = themed(Theme::default(), state);
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.snapshot("welcome-updates-dark");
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
    assert_eq!(harness.state().assistant.page(), Page::Updates);
}

/// A snap has no Updates page: the pages are the others, in the same order, and a record
/// naming it reads as none.
#[test]
fn a_snap_has_no_updates_page() {
    let with = Page::offered(true);
    let without = Page::offered(false);
    assert!(with.contains(&Page::Updates));
    assert!(!without.contains(&Page::Updates));
    let others: Vec<Page> = with
        .iter()
        .copied()
        .filter(|page| *page != Page::Updates)
        .collect();
    assert_eq!(others, without);
    assert_eq!(with[with.len() - 2], Page::Updates, "before Your photos");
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

/// Editing where `--conf` sets the workspace for this run: its rows rest, saying why, and a
/// click or an arrow sets nothing; Next still goes on.
#[test]
fn a_workspace_given_for_the_run_leaves_the_editor_rows_resting() {
    let mut state = shown(Page::Editing);
    state.workspace_off = Some("Set by --conf for this run".to_owned());
    let mut harness = themed(Theme::default(), state);
    for row in ["darktable", "Another raw editor", "New to raw editing"] {
        assert!(
            harness.get_by_label(row).accesskit_node().is_disabled(),
            "{row}"
        );
        harness.get_by_label(row).click();
        // The reason's tooltip, shown over a resting row, keeps asking for frames.
        harness.run_steps(10);
    }
    harness.key_press(Key::ArrowDown);
    harness.run_steps(10);
    assert_eq!(asked(&mut harness), []);
    assert_eq!(harness.state().assistant.editing(), None);
    harness.get_by_label("darktable").hover();
    harness.run_steps(10);
    harness.get_by_label("Set by --conf for this run");
    harness.get_by_label("Next").click();
    harness.run_steps(10);
    assert_eq!(harness.state().assistant.page(), Page::Look);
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

/// Touch mode as a test shows it: the assistant on `page`, the window 820 by 520.
fn touching(page: Page) -> Shown {
    Shown {
        touch: true,
        ..shown(page)
    }
}

/// The steps' items, in order, as screen readers hear them, with where each is drawn.
fn steps(harness: &Harness<'_, Shown>) -> Vec<(String, egui::Rect)> {
    let list = harness.get_by_role_and_label(Role::List, "Setup steps");
    list.get_all_by_role(Role::ListItem)
        .map(|item| {
            (
                item.accesskit_node().label().unwrap_or_default(),
                item.rect(),
            )
        })
        .collect()
}

/// The page's options, with where each is drawn.
fn rows(harness: &Harness<'_, Shown>) -> Vec<egui::Rect> {
    harness
        .get_all_by_role(Role::ListBoxOption)
        .map(|row| row.rect())
        .collect()
}

/// In Touch mode the steps are a header: dots in a row at the window's top, under the strip,
/// the one shown marked, the page's rows under them reaching the window's edges. In Standard
/// they stay a column at the first column's foot, the rows in the second column.
#[test]
fn touch_mode_makes_the_steps_a_header_of_dots_over_a_page_that_fills_the_window() {
    let harness = themed(Theme::default(), touching(Page::Look));
    let items = steps(&harness);
    let names: Vec<&str> = items.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        ["Language", "Editing", "Look", "Import", "Updates", "Photos"]
    );
    let header = start::STRIP + filling::HEADER;
    for (name, rect) in &items {
        assert!(
            rect.center().y > start::STRIP && rect.center().y < header,
            "{name}"
        );
        assert_eq!(rect.center().y, items[0].1.center().y, "{name}: one row");
    }
    let xs: Vec<f32> = items.iter().map(|(_, rect)| rect.center().x).collect();
    assert!(xs.windows(2).all(|pair| pair[0] < pair[1]), "{xs:?}");
    assert!(xs[0] > SIZE.x / 2.0, "at the header's end: {xs:?}");
    // The one shown is the current step, in the accent.
    let look = harness.get_by_role_and_label(Role::ListItem, "Look");
    assert_eq!(
        look.accesskit_node().data().aria_current(),
        Some(egui::accesskit::AriaCurrent::Step)
    );
    // The page has the window's width: no first column beside it.
    for row in rows(&harness) {
        assert!(row.top() > header, "{row:?}");
        assert!(
            row.left() < SIZE.x / 8.0 && row.right() > SIZE.x * 7.0 / 8.0,
            "{row:?}"
        );
    }
    let next = harness.get_by_role_and_label(Role::Button, "Next").rect();
    assert!(
        next.right() > SIZE.x - 40.0 && next.bottom() < SIZE.y,
        "{next:?}"
    );

    let harness = on(Page::Look);
    let items = steps(&harness);
    let first = items[0].1;
    assert!(
        items
            .iter()
            .all(|(_, rect)| rect.center().x == first.center().x)
    );
    assert!(items.iter().all(|(_, rect)| rect.right() < SIZE.x / 3.0));
    assert!(
        items
            .windows(2)
            .all(|pair| pair[0].1.top() < pair[1].1.top())
    );
    for row in rows(&harness) {
        assert!(row.left() > SIZE.x / 3.0, "{row:?}");
    }
}

/// The rows keep a finger's size in Touch mode, each at least 44 points high and the foot's
/// buttons too; Standard's are the recents' own, a language 40 high.
#[test]
fn touch_mode_keeps_its_rows_and_buttons_at_touch_size() {
    let touching = themed(Theme::default(), touching(Page::Language));
    let standard = on(Page::Language);
    let heights = |harness: &Harness<'_, Shown>| -> Vec<f32> {
        rows(harness).iter().map(|row| row.height()).collect()
    };
    assert!(
        heights(&touching).iter().all(|h| *h >= 44.0),
        "{:?}",
        heights(&touching)
    );
    assert!(heights(&standard).iter().all(|h| (*h - 40.0).abs() < 0.5));
    for name in ["Next", "Skip"] {
        let button = touching.get_by_role_and_label(Role::Button, name).rect();
        assert!(button.height() >= 44.0, "{name}: {button:?}");
    }
    // Import's Choose… and its field, and the rows under them.
    let import = themed(Theme::default(), self::touching(Page::Import));
    assert!(
        import
            .get_by_role_and_label(Role::Button, "Choose…")
            .rect()
            .height()
            >= 44.0
    );
    assert!(rows(&import).iter().all(|row| row.height() >= 44.0));
    // The page scrolls where it is taller than its room: its last row is reached, and drawn
    // above the foot, never over it.
    let mut import = import;
    import
        .get_by_role_and_label(Role::ListBoxOption, "By year and import name")
        .scroll_to_me();
    import.run();
    let last = import.get_by_role_and_label(Role::ListBoxOption, "By year and import name");
    let next = import.get_by_role_and_label(Role::Button, "Next").rect();
    assert!(
        last.rect().bottom() <= next.top(),
        "{:?} over {next:?}",
        last.rect()
    );
}

/// Your photos without All files access, on Android: both rows are disabled, saying why in
/// their tooltips, and Allow Access to All Files… asks for it, the start window's own
/// request; with access there is no line, no button, and both rows ask as ever. In Touch
/// mode the page makes the request, having no first column; in Standard the first column
/// does, once.
#[test]
fn your_photos_without_all_files_access_disables_both_rows_and_offers_to_allow_it() {
    let why = "Apertrust opens your photos where they are";
    let allow = "Allow Access to All Files…";
    for touch in [true, false] {
        let mut state = shown(Page::Photos);
        state.touch = touch;
        state.files = false;
        let mut harness = themed(Theme::default(), state);
        for name in ["Download and Open", "Choose Folder…"] {
            let button = harness.get_by_role_and_label(Role::Button, name);
            assert!(
                button.accesskit_node().is_disabled(),
                "{name}, touch {touch}"
            );
            harness.get_by_role_and_label(Role::Button, name).click();
            harness.run();
        }
        assert_eq!(asked(&mut harness), [], "touch {touch}");
        let lines: Vec<_> = harness.query_all_by_label_contains(why).collect();
        assert_eq!(lines.len(), 1, "one line saying why, touch {touch}");
        assert_eq!(harness.get_all_by_label(allow).count(), 1, "touch {touch}");
        click(&mut harness, allow);
        assert_eq!(asked(&mut harness), [Asked::AllowFiles], "touch {touch}");
    }
    for touch in [true, false] {
        let mut state = shown(Page::Photos);
        state.touch = touch;
        let mut harness = themed(Theme::default(), state);
        assert!(harness.query_by_label(allow).is_none(), "touch {touch}");
        assert!(
            harness.query_by_label_contains(why).is_none(),
            "touch {touch}"
        );
        click(&mut harness, "Download and Open");
        click(&mut harness, "Choose Folder…");
        assert_eq!(asked(&mut harness), [Asked::Samples, Asked::OwnFolder]);
    }
}

/// The header is never drawn in Standard, nor the first column in Touch: the logo is the
/// image named for the app once.
#[test]
fn the_logo_is_drawn_once_in_either_layout() {
    for touch in [true, false] {
        let mut state = shown(Page::Look);
        state.touch = touch;
        let harness = themed(Theme::default(), state);
        assert_eq!(
            harness.get_all_by_role(Role::Image).count(),
            1,
            "touch {touch}"
        );
    }
}

#[test]
fn welcome_in_touch_mode() {
    let mut harness = themed(Theme::default(), touching(Page::Editing));
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.snapshot("welcome-touch-dark");
}

#[test]
fn your_photos_in_touch_mode_without_all_files_access() {
    let mut state = touching(Page::Photos);
    state.files = false;
    let mut harness = themed(Theme::default(), state);
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.snapshot("welcome-photos-touch-files-dark");
}
