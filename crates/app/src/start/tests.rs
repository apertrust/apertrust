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

use super::*;
use crate::collections;
use apertrust_ui::testing::harness;
use apertrust_ui::{Builtin, Locale, Theme};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// Why a recent of the test's cannot be opened.
#[derive(Clone, Copy)]
enum Mark {
    Gone,
    Failed(&'static str),
}

/// The start window as a test holds it: the recents, as paths with their marks, the list,
/// whether the close button is drawn, whether the person's files can be read, and what was
/// asked.
struct Shown {
    recents: Vec<(PathBuf, Option<Mark>)>,
    list: List,
    close: bool,
    files: bool,
    asked: Vec<Asked>,
}

const HOME: &str = "/Users/me";

/// The build's version, fixed, so the snapshots hold from one commit to the next.
const VERSION: &str = "0.1.0+197~g9201df0";

/// Five recents, newest first, the fourth gone.
fn sample() -> Vec<(PathBuf, Option<Mark>)> {
    [
        ("/Users/me/Pictures/2026-10 Lisbon", None),
        ("/Volumes/Main-Storage/Photos/Family", None),
        ("/Users/me/Pictures/2026-09 Mountains", None),
        ("/Volumes/SD-128/DCIM", Some(Mark::Gone)),
        ("/Users/me/Pictures/2026-08 Wedding, Kraków", None),
    ]
    .into_iter()
    .map(|(path, mark)| (PathBuf::from(path), mark))
    .collect()
}

fn window(recents: Vec<(PathBuf, Option<Mark>)>) -> Harness<'static, Shown> {
    themed(Theme::default(), recents, false)
}

fn themed(
    theme: Theme,
    recents: Vec<(PathBuf, Option<Mark>)>,
    close: bool,
) -> Harness<'static, Shown> {
    localised(theme, Locale::EnGb, recents, close)
}

fn localised(
    theme: Theme,
    locale: Locale,
    recents: Vec<(PathBuf, Option<Mark>)>,
    close: bool,
) -> Harness<'static, Shown> {
    // A frame's time as a display's, so two clicks a frame apart are a double-click.
    let mut harness = harness()
        .with_size(SIZE)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, theme.clone());
            apertrust_ui::set_locale(ctx, locale);
            ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(
            |ui, shown: &mut Shown| {
                let recents: Vec<Recent<'_>> = shown
                    .recents
                    .iter()
                    .map(|(path, mark)| Recent {
                        kind: crate::recents::OpenKind::Folder,
                        path,
                        missing: mark.map(|mark| match mark {
                            Mark::Gone => Missing::Gone,
                            Mark::Failed(why) => Missing::Failed(why),
                        }),
                    })
                    .collect();
                let window = super::Shown {
                    home: Some(Path::new(HOME)),
                    close: shown.close,
                    keys: true,
                    version: VERSION,
                    files: shown.files,
                };
                let asked = show(ui, &recents, &mut shown.list, window, None);
                shown.asked.extend(asked);
            },
            Shown {
                recents,
                list: List::shown(),
                close,
                files: true,
                asked: Vec::new(),
            },
        );
    harness.run();
    harness
}

/// The recent whose row is chosen, by its name, as screen readers hear it.
fn chosen(harness: &Harness<'_, Shown>) -> String {
    let options = harness.get_all_by_role(Role::ListBoxOption);
    let chosen: Vec<String> = options
        .filter(|row| row.accesskit_node().data().is_selected() == Some(true))
        .filter_map(|row| row.accesskit_node().label())
        .collect();
    assert_eq!(chosen.len(), 1, "{chosen:?}");
    chosen[0].clone()
}

fn press(harness: &mut Harness<'_, Shown>, key: egui::Key) {
    harness.key_press(key);
    harness.run();
}

#[test]
fn the_start_window_in_the_dark_theme() {
    let mut harness = window(sample());
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.snapshot("start-window-dark");
}

#[test]
fn the_start_window_in_the_light_theme() {
    let mut harness = themed(Theme::builtin(Builtin::Light), sample(), false);
    harness.event(egui::Event::PointerGone);
    harness.run();
    harness.snapshot("start-window-light");
}

/// To screen readers a list box named Recents, of options each named by its name and
/// described by its kind and its path, written from `~`, and why it cannot be opened where
/// it cannot; the first chosen as the window shows.
#[test]
fn each_recent_is_its_kind_name_and_path_and_missing_where_it_is() {
    let mut recents = sample();
    recents[2].1 = Some(Mark::Failed("Permission denied"));
    let harness = window(recents);
    harness.get_by_role_and_label(Role::ListBox, "Recents");
    let about = |name: &str| {
        let row = harness.get_by_role_and_label(Role::ListBoxOption, name);
        let data = row.accesskit_node().data().clone();
        (data.is_selected(), data.description().map(str::to_owned))
    };
    let lisbon = (
        Some(true),
        Some("Folder, ~/Pictures/2026-10 Lisbon".to_owned()),
    );
    assert_eq!(about("2026-10 Lisbon"), lisbon);
    let family = (
        Some(false),
        Some("Folder, /Volumes/Main-Storage/Photos/Family".to_owned()),
    );
    assert_eq!(about("Family"), family);
    let gone = "Folder, /Volumes/SD-128/DCIM. This folder is no longer there.";
    assert_eq!(about("DCIM"), (Some(false), Some(gone.to_owned())));
    let failed = "Folder, ~/Pictures/2026-09 Mountains. This folder could not be opened. \
                  Permission denied";
    assert_eq!(
        about("2026-09 Mountains"),
        (Some(false), Some(failed.to_owned()))
    );
}

/// ↑, ↓, Home and End choose in the list, the focus staying on the chosen row; Enter opens
/// the recent chosen; Escape closes the window.
#[test]
fn the_list_s_keys_choose_and_open_and_escape_closes() {
    let mut harness = window(sample());
    assert_eq!(chosen(&harness), "2026-10 Lisbon");
    assert!(
        harness
            .get_by_role_and_label(Role::ListBoxOption, "2026-10 Lisbon")
            .is_focused()
    );
    press(&mut harness, egui::Key::ArrowDown);
    press(&mut harness, egui::Key::ArrowDown);
    assert_eq!(chosen(&harness), "2026-09 Mountains");
    assert!(
        harness
            .get_by_role_and_label(Role::ListBoxOption, "2026-09 Mountains")
            .is_focused()
    );
    press(&mut harness, egui::Key::End);
    assert_eq!(chosen(&harness), "2026-08 Wedding, Kraków");
    press(&mut harness, egui::Key::ArrowDown);
    assert_eq!(chosen(&harness), "2026-08 Wedding, Kraków");
    press(&mut harness, egui::Key::Home);
    press(&mut harness, egui::Key::ArrowUp);
    assert_eq!(chosen(&harness), "2026-10 Lisbon");
    press(&mut harness, egui::Key::ArrowDown);
    press(&mut harness, egui::Key::Enter);
    let family = PathBuf::from("/Volumes/Main-Storage/Photos/Family");
    assert_eq!(harness.state().asked, [Asked::Open(family)]);
    press(&mut harness, egui::Key::Escape);
    assert_eq!(harness.state().asked.last(), Some(&Asked::Close));
}

/// The ways in sit in the first third, in order, the last ending level with Open; the
/// recents and Open in the other two thirds.
#[test]
fn the_ways_in_are_in_the_first_column_ending_level_with_open() {
    let harness = window(sample());
    let split = SIZE.x / 3.0;
    let button = |name: &str| harness.get_by_role_and_label(Role::Button, name).rect();
    let ways = ["New Library…", "Open Folder…"].map(button);
    for pair in ways.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top(), "{pair:?}");
    }
    for way in ways {
        assert!(way.right() <= split, "{way:?}");
        assert_eq!(way.height(), 26.0, "{way:?}");
    }
    let open = button("Open");
    assert!(open.left() >= split, "{open:?}");
    assert!((ways[1].bottom() - open.bottom()).abs() < 0.5, "{open:?}");
    for row in harness.get_all_by_role(Role::ListBoxOption) {
        let row = row.rect();
        assert!(row.left() >= split, "{row:?}");
    }
}

/// The first column shows the version cut at its `~` and what the app is, on two lines,
/// with no copyright.
#[test]
fn the_version_is_cut_at_its_tilde() {
    let harness = window(sample());
    harness.get_by_label("0.1.0+197");
    assert!(harness.query_by_label_contains("g9201df0").is_none());
    assert!(harness.query_by_label_contains("©").is_none());
    harness.get_by_label("A free, non-destructive\nraw photo editor");
    assert_eq!(short_version("0.1.0"), "0.1.0");
    assert_eq!(short_version("0.0.0+12~gabc1234-dirty"), "0.0.0+12");
}

/// Tab follows the reading order, the first column then the second: from the list it goes
/// to Open, then round to the first of the ways in that can be pressed; Shift+Tab from the
/// list goes back to that one.
#[test]
fn tab_follows_the_reading_order() {
    let mut recents = sample();
    recents.retain(|(_, mark)| mark.is_none());
    let focused = |harness: &Harness<'_, Shown>, name: &str| {
        harness
            .get_by_role_and_label(Role::Button, name)
            .is_focused()
    };
    let mut harness = window(recents.clone());
    press(&mut harness, egui::Key::Tab);
    assert!(focused(&harness, "Open"));
    press(&mut harness, egui::Key::Tab);
    assert!(focused(&harness, "Open Folder…"));
    let mut harness = window(recents);
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.run();
    assert!(focused(&harness, "Open Folder…"));
    // The list's keys are the list's alone: Enter presses the button with the focus.
    press(&mut harness, egui::Key::Enter);
    assert_eq!(harness.state().asked, [Asked::OpenFolder]);
}

/// A way in that comes later says so under the pointer.
#[test]
fn a_way_in_that_comes_later_says_so() {
    let mut harness = window(sample());
    assert!(
        harness
            .query_by_label("Coming in a later version")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "New Library…")
        .hover();
    harness.run();
    harness.get_by_label("Coming in a later version");
}

/// A longer translation of what the app is wraps within the first column.
#[test]
fn the_words_wrap_within_the_first_column() {
    let harness = localised(Theme::default(), Locale::Pseudo, sample(), false);
    let words = apertrust_ui::Translator::new(Locale::Pseudo).text("start-tagline");
    let shown = harness.get_by_label(&words).rect();
    assert!(shown.right() < SIZE.x / 3.0, "{shown:?}");
}

/// A click chooses a recent, Open opens the one chosen, and a double-click opens one.
#[test]
fn open_opens_the_recent_chosen_and_a_double_click_opens_one() {
    let mut harness = window(sample());
    harness
        .get_by_role_and_label(Role::ListBoxOption, "2026-09 Mountains")
        .click();
    harness.run();
    assert_eq!(chosen(&harness), "2026-09 Mountains");
    harness.get_by_role_and_label(Role::Button, "Open").click();
    harness.run();
    let mountains = PathBuf::from("/Users/me/Pictures/2026-09 Mountains");
    assert_eq!(harness.state().asked, [Asked::Open(mountains)]);
    // Two clicks a frame apart, in a window of their own, so no click before them makes
    // them the end of a triple-click.
    let mut harness = window(sample());
    for _ in 0..2 {
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Family")
            .click();
        harness.step();
    }
    harness.run();
    let family = PathBuf::from("/Volumes/Main-Storage/Photos/Family");
    assert_eq!(harness.state().asked, [Asked::Open(family)]);
}

/// A recent whose opening failed this run is marked so, with Locate… and Remove from the
/// List, but not greyed, as Open Recent's: Open stays enabled while it is chosen, and Enter
/// tries it again.
#[test]
fn a_recent_that_failed_to_open_tries_again() {
    let mut recents = sample();
    recents[2].1 = Some(Mark::Failed("Permission denied"));
    recents[3].1 = None;
    let mut harness = window(recents);
    press(&mut harness, egui::Key::ArrowDown);
    press(&mut harness, egui::Key::ArrowDown);
    assert_eq!(chosen(&harness), "2026-09 Mountains");
    let open = harness.get_by_role_and_label(Role::Button, "Open");
    assert!(!open.accesskit_node().is_disabled());
    press(&mut harness, egui::Key::Enter);
    let mountains = PathBuf::from("/Users/me/Pictures/2026-09 Mountains");
    assert_eq!(harness.state().asked, [Asked::Open(mountains)]);
    harness.get_by_role_and_label(Role::Button, "Locate…");
}

/// A recent found gone offers Locate… and Remove from the List, and cannot be opened: Open
/// is disabled while it is chosen, and Enter does nothing.
#[test]
fn a_missing_recent_offers_locate_and_remove_and_never_opens() {
    let mut harness = window(sample());
    let card = PathBuf::from("/Volumes/SD-128/DCIM");
    harness
        .get_by_role_and_label(Role::Button, "Locate…")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Remove from the List")
        .click();
    harness.run();
    assert_eq!(
        harness.state().asked,
        [Asked::Locate(card.clone()), Asked::Remove(card)]
    );
    harness.state_mut().asked.clear();
    harness
        .get_by_role_and_label(Role::ListBoxOption, "DCIM")
        .click();
    harness.run();
    assert_eq!(chosen(&harness), "DCIM");
    let open = harness.get_by_role_and_label(Role::Button, "Open");
    assert!(open.accesskit_node().is_disabled());
    press(&mut harness, egui::Key::Enter);
    assert!(harness.state().asked.is_empty());
}

/// Without the person's files nothing opens: Open, Open Folder… and a missing recent's
/// Locate… are disabled, saying why, and a click, Enter or a double-click asks nothing; the
/// button that allows them asks for All files access.
#[test]
fn without_the_person_s_files_nothing_opens_and_the_allow_button_asks_for_them() {
    let mut harness = window(sample());
    harness.state_mut().files = false;
    harness.run();
    for name in ["Open Folder…", "Locate…"] {
        harness.get_by_role_and_label(Role::Button, name).hover();
        harness.run();
        harness.get_by_label("Allow access to all files first, in the start window");
    }
    // Two clicks a frame apart first, so no click before them makes them a triple-click.
    for _ in 0..2 {
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Family")
            .click();
        harness.step();
    }
    harness.run();
    assert_eq!(chosen(&harness), "Family");
    press(&mut harness, egui::Key::Enter);
    for name in ["Open", "Open Folder…", "Locate…"] {
        let button = harness.get_by_role_and_label(Role::Button, name);
        assert!(button.accesskit_node().is_disabled(), "{name}");
        button.click();
        harness.run();
    }
    assert!(
        harness.state().asked.is_empty(),
        "{:?}",
        harness.state().asked
    );
    harness
        .get_by_role_and_label(Role::Button, "Allow Access to All Files…")
        .click();
    harness.run();
    assert_eq!(harness.state().asked, [Asked::AllowFiles]);
}

/// Libraries come later: New Library… is there, disabled, saying so; with nothing opened
/// yet, the list says so and Open is disabled.
#[test]
fn what_comes_later_is_disabled_and_an_empty_list_says_nothing_opened_yet() {
    let harness = window(Vec::new());
    let new_library = harness.get_by_role_and_label(Role::Button, "New Library…");
    assert!(new_library.accesskit_node().is_disabled());
    harness.get_by_label("Nothing opened yet");
    let open = harness.get_by_role_and_label(Role::Button, "Open");
    assert!(open.accesskit_node().is_disabled());
    let open_folder = harness.get_by_role_and_label(Role::Button, "Open Folder…");
    assert!(!open_folder.accesskit_node().is_disabled());
}

/// Where the app draws the window's frame, Windows' and Linux's, the strip ends in a close
/// button, which closes the window; a drag on the strip moves it.
#[test]
fn the_strip_s_close_button_closes_and_a_drag_moves_the_window() {
    let mut harness = themed(Theme::default(), sample(), true);
    harness.get_by_role_and_label(Role::Button, "Close").click();
    harness.run();
    assert_eq!(harness.state().asked, [Asked::Close]);
    harness.state_mut().asked.clear();
    let at = egui::pos2(SIZE.x / 2.0, STRIP / 2.0);
    harness.event(egui::Event::PointerMoved(at));
    harness.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    harness.event(egui::Event::PointerMoved(at + egui::vec2(40.0, 10.0)));
    harness.run();
    assert_eq!(harness.state().asked, [Asked::Move]);
    // The Mac's window buttons are AppKit's: the app draws no close of its own there.
    let mac = window(sample());
    assert!(mac.query_by_role_and_label(Role::Button, "Close").is_none());
}

/// What the window asks of the folders is Collections' to carry out; its own is not.
#[test]
fn what_it_asks_of_the_folders_is_collections_s() {
    let path = PathBuf::from("/photos/Wedding");
    assert_eq!(
        Asked::Open(path.clone()).library(),
        Some(collections::Asked::Open(path.clone()))
    );
    assert_eq!(
        Asked::OpenFolder.library(),
        Some(collections::Asked::OpenFolder)
    );
    assert_eq!(
        Asked::Locate(path.clone()).library(),
        Some(collections::Asked::Locate(path.clone()))
    );
    assert_eq!(
        Asked::Remove(path.clone()).library(),
        Some(collections::Asked::Remove(path))
    );
    for own in [Asked::Close, Asked::Move, Asked::Menu] {
        assert_eq!(own.library(), None);
    }
}

/// The main window keeps its own size and place, never the start window's, nor the start
/// window's size it has for a moment after it.
#[test]
fn the_main_window_keeps_its_own_placement_never_the_start_window_s() {
    let mut window = Window::new(true, 1.0);
    assert!(!window.keeps_placement(SIZE));
    window.shown = false;
    window.settling = Some(SIZE * 1.5);
    assert!(!window.keeps_placement(SIZE * 1.5));
    assert!(window.settling.is_some());
    assert!(window.keeps_placement(egui::vec2(1400.0, 900.0)));
    assert_eq!(window.settling, None);
    assert!(window.keeps_placement(SIZE * 1.5));
}
