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

//! Help in every place that offers it (decision 97): each opens the Apertrust Guide's page
//! of its topic, and where the platform cannot ask first, is drawn disabled saying why.

use super::help_guide::{helped, start_page};
use super::*;

/// Help's settings with the Guide's own address agreed to, so Help opens at once.
fn agreed() -> settings::Help {
    let url = "https://guide.apertrust.org".to_owned();
    settings::Help {
        url: url.clone(),
        allowed: Some(url),
        samples: None,
    }
}

/// The Guide's page of `topic` for this build, in British English.
fn page(topic: &str) -> String {
    format!("{}{topic}/", start_page("https://guide.apertrust.org"))
}

/// Help chosen in the menu `opener` opened: its last item, a line before it.
fn choose_help(harness: &mut Harness<'_, Bench>, opener: &str) {
    harness.get_by_role_and_label(Role::Button, opener).click();
    harness.run();
    choose_last_help(harness, opener);
}

/// Help chosen in the menu open, `what`: its last item.
fn choose_last_help(harness: &mut Harness<'_, Bench>, what: &str) {
    let items: Vec<String> = (harness.query_all_by_role(Role::MenuItem))
        .filter_map(|item| item.accesskit_node().label())
        .collect();
    assert_eq!(
        items.last().map(String::as_str),
        Some("Help"),
        "{what}: {items:?}"
    );
    harness
        .get_by_role_and_label(Role::MenuItem, "Help")
        .click();
    harness.run();
}

/// Where each place's menu opens: the browser bar's options and the Browser's own menu on
/// a right-click, on the bar and on the list's empty space; the Tools panel's ⋮ on a
/// click; the toolbar menu on a right-click on Undo. Each with the topic its Help opens.
const PLACES: [(&str, &str); 4] = [
    ("browser bar", "browser"),
    ("browser", "browser"),
    ("tools panel", "tools-panel"),
    ("toolbar", "toolbar"),
];

/// Opens the menu of `place` ([`PLACES`]), checking it is that menu, by its name.
fn open_place(harness: &mut Harness<'_, Bench>, place: &str) {
    let rect =
        |harness: &Harness<'_, Bench>, role, name| harness.get_by_role_and_label(role, name).rect();
    match place {
        "browser bar" => {
            let bar = rect(harness, Role::Toolbar, "Browser bar");
            right_click_at(harness, bar.center());
        }
        "browser" => {
            let list = rect(harness, Role::List, "Browser");
            right_click_at(harness, list.center());
        }
        "tools panel" => {
            harness
                .get_by_role_and_label(Role::Button, "Tab options")
                .click();
            harness.run();
        }
        "toolbar" => {
            let undo = rect(harness, Role::Button, "Undo");
            right_click_at(harness, undo.center());
        }
        other => panic!("no place {other}"),
    }
    let menu = match place {
        "browser bar" => "Browser options",
        "browser" => "Browser",
        "tools panel" => "Tab options",
        _ => "Toolbar",
    };
    assert!(menu_open(harness, menu), "{place}: {menu}");
}

/// A Tools panel tool's ⋯ ends with Help, which opens its page: a processing tool's under
/// `tools/processing`, by its id, a utility's under `tools/utility`.
#[test]
fn a_tool_s_options_end_with_help_opening_its_page() {
    for (opener, topic) in [
        ("White balance options", "tools/processing/temperature"),
        ("Scopes options", "tools/utility/scopes"),
    ] {
        let mut harness = helped(agreed());
        harness.run();
        choose_help(&mut harness, opener);
        assert_eq!(harness.state().stand.urls(), [page(topic)], "{opener}");
    }
}

/// Where Help would ask first and the platform cannot, the item in `opener`'s menu is the
/// last, drawn disabled saying why, and choosing it opens nothing.
fn help_drawn_disabled(harness: &mut Harness<'_, Bench>, opener: &str) {
    harness.get_by_role_and_label(Role::Button, opener).click();
    harness.run();
    let item = harness.get_by_role_and_label(Role::MenuItem, "Help");
    assert!(item.accesskit_node().is_disabled(), "{opener}");
    let why = item.accesskit_node().description().unwrap_or_default();
    assert!(why.contains("can’t be shown here yet"), "{opener}: {why}");
    item.click();
    harness.run();
    assert!(
        harness.state().stand.urls().is_empty(),
        "{opener}: nothing opens"
    );
}

/// On Windows, until its task dialog is built, a tool's Help is drawn disabled with Help ›
/// Apertrust Guide's reason, its address not yet agreed to.
#[test]
fn without_alerts_a_tool_s_help_is_disabled_saying_why() {
    let os = OperatingSystem::Windows;
    let mut harness = helped_on(os, FakeHost::on(os), settings::Help::default());
    harness.run();
    help_drawn_disabled(&mut harness, "White balance options");
}

/// What the workspace gives a tool's ⋯ holds Help only for a tool with a place in it: the
/// Import tool, in the Import sheet alone, takes none, its Help the sheet's footer's.
#[test]
fn the_import_tool_s_options_take_no_help() {
    let folder = crate::testing::settings::Folder::new("help-import-options");
    let shell = essentials(&folder, false);
    let ctx = egui::Context::default();
    let state = shell.state(&ctx, false, false);
    let words = |tool| -> Vec<String> {
        let head = shell.layout_head(&ctx, tool, &state);
        (head.options.iter())
            .filter_map(|entry| match entry {
                popup::Entry::Item(item) => Some(item.text.clone()),
                _ => None,
            })
            .collect()
    };
    assert_eq!(words("exposure").last().map(String::as_str), Some("Help"));
    let import = apertrust_tools::utility::import::ID;
    assert!(
        !words(import).contains(&"Help".to_owned()),
        "{:?}",
        words(import)
    );
}

/// The browser bar's options, the Browser's own menu, the Tools panel's ⋮ and the toolbar
/// menu each end with Help, a line before it, which opens the place's page.
#[test]
fn each_place_s_menu_ends_with_help_opening_its_page() {
    for (place, topic) in PLACES {
        let mut harness = helped(agreed());
        harness.run();
        open_place(&mut harness, place);
        choose_last_help(&mut harness, place);
        assert_eq!(harness.state().stand.urls(), [page(topic)], "{place}");
    }
}

/// On Windows, until its task dialog is built, each place's Help is drawn disabled with
/// Help › Apertrust Guide's reason, its address not yet agreed to, and opens nothing.
#[test]
fn without_alerts_each_place_s_help_is_disabled_saying_why() {
    let os = OperatingSystem::Windows;
    for (place, _) in PLACES {
        let mut harness = helped_on(os, FakeHost::on(os), settings::Help::default());
        harness.run();
        open_place(&mut harness, place);
        let item = harness.get_by_role_and_label(Role::MenuItem, "Help");
        assert!(item.accesskit_node().is_disabled(), "{place}");
        let why = item.accesskit_node().description().unwrap_or_default();
        assert!(why.contains("can’t be shown here yet"), "{place}: {why}");
        item.click();
        harness.run();
        assert!(
            harness.state().stand.urls().is_empty(),
            "{place}: nothing opens"
        );
    }
}

/// The bench on `os` with Import open inside the main window, on a card, and Help's
/// settings `help`.
fn importing(os: OperatingSystem, help: settings::Help) -> Harness<'static, Bench> {
    let settings = Settings {
        help,
        import_opens: components::ImportWindow::Inside,
        ..Settings::default()
    };
    let mut harness = bench_in(os, &settings, egui::vec2(1440.0, 900.0), 1.0);
    harness.run();
    let ctx = harness.ctx.clone();
    let sheet = crate::testing::import::on_card();
    harness.state_mut().answer(Ask::Task(Box::new(sheet)), &ctx);
    harness.run();
    harness
}

/// The Import sheet's Help, at its footer's start, opens the page `import`; on Windows,
/// its address not yet agreed to, it is drawn disabled, saying why, and opens nothing.
#[test]
fn the_import_sheet_s_help_opens_its_page() {
    let mut harness = importing(OperatingSystem::Nix, agreed());
    harness.get_by_role_and_label(Role::Button, "Help").click();
    harness.run();
    assert_eq!(harness.state().stand.urls(), [page("import")]);

    let os = OperatingSystem::Windows;
    let mut harness = importing(os, settings::Help::default());
    let help = harness.get_by_role_and_label(Role::Button, "Help");
    assert!(help.accesskit_node().is_disabled());
    let why = help.accesskit_node().description().unwrap_or_default();
    assert!(why.contains("can’t be shown here yet"), "{why}");
    help.click();
    harness.run();
    assert!(harness.state().stand.urls().is_empty(), "nothing opens");
}

/// Settings open on `os` with Help's settings `help`, its window drawn as the host draws
/// it, and the bench.
fn in_settings(
    os: OperatingSystem,
    help: settings::Help,
) -> (Harness<'static, Bench>, egui_kittest::Harness<'static>) {
    let host = FakeHost::on(os);
    let mut harness = helped_on(os, host.clone(), help);
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().answer(Ask::Settings, &ctx);
    harness.run();
    let window = host.draw(os);
    (harness, window)
}

/// Settings' footer starts with Help, which opens the Guide's page of the page shown,
/// `settings/<page>`; on Windows, its address not yet agreed to, it is drawn disabled,
/// saying why, and opens nothing.
#[test]
fn settings_help_opens_the_page_shown() {
    let (mut harness, mut window) = in_settings(OperatingSystem::Nix, agreed());
    window.get_by_role_and_label(Role::Button, "Help").click();
    window.run();
    harness.run();
    assert_eq!(harness.state().stand.urls(), [page("settings/general")]);
    window.get_by_label("Storage").click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Help").click();
    window.run();
    harness.run();
    let urls = [page("settings/general"), page("settings/storage")];
    assert_eq!(harness.state().stand.urls(), urls);

    let (mut harness, mut window) =
        in_settings(OperatingSystem::Windows, settings::Help::default());
    let help = window.get_by_role_and_label(Role::Button, "Help");
    assert!(help.accesskit_node().is_disabled());
    let why = help.accesskit_node().description().unwrap_or_default();
    assert!(why.contains("can’t be shown here yet"), "{why}");
    help.click();
    window.run();
    harness.run();
    assert!(harness.state().stand.urls().is_empty(), "nothing opens");
}

/// Runs `help` as its keys would, from a key of the test's: it has none by default.
fn press_help(harness: &mut Harness<'_, Bench>) {
    let shortcut = actions::Shortcut {
        modifiers: Modifiers::COMMAND | Modifiers::SHIFT | Modifiers::ALT,
        key: Key::F13,
    };
    let shell = &mut harness.state_mut().shell;
    if shell.keymap.keys(ActionId::HELP).is_empty() {
        shell
            .keymap
            .set(&shell.registry, ActionId::HELP, vec![shortcut]);
    }
    press_in_frame(harness, shortcut.modifiers, shortcut.key);
    harness.run();
}

/// `help` opens the page of what has the focus: a tool's header its tool's; with no
/// header focused, nothing.
#[test]
fn help_opens_the_page_of_the_tool_whose_header_has_the_focus() {
    let mut harness = helped(agreed());
    harness.run();
    let keys = harness.state().shell.keymap.keys(ActionId::HELP).len();
    assert_eq!(keys, 0, "no default key");
    press_help(&mut harness);
    assert!(harness.state().stand.urls().is_empty(), "nothing focused");
    harness
        .get_by_role_and_label(Role::Button, "White balance")
        .focus();
    harness.run();
    press_help(&mut harness);
    let urls = [page("tools/processing/temperature")];
    assert_eq!(harness.state().stand.urls(), urls);
}

/// Where Help cannot run, on Windows with its address not yet agreed to, `help` on a
/// tool's header opens nothing; nor in the Import sheet with its footer's Help button
/// focused, `help` resting under the modal sheet, whose Help is that button.
#[test]
fn help_rests_where_help_cannot_run_or_nothing_focused_has_a_topic() {
    let os = OperatingSystem::Windows;
    let mut harness = helped_on(os, FakeHost::on(os), settings::Help::default());
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "White balance")
        .focus();
    harness.run();
    press_help(&mut harness);
    assert!(harness.state().stand.urls().is_empty(), "Help cannot run");

    let mut harness = importing(OperatingSystem::Nix, agreed());
    harness.get_by_role_and_label(Role::Button, "Help").focus();
    harness.run();
    press_help(&mut harness);
    assert!(harness.state().stand.urls().is_empty(), "the sheet's own");
}
