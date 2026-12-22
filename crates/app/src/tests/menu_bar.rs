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

//! The menu button's menus, F10 and access keys.

use super::*;
use crate::testing::actions::registry;

/// Whether the app asked the session to open the folder at `path` since the test last
/// looked.
fn opens_folder(harness: &mut Harness<'_, Bench>, path: &Path) -> bool {
    let open = Command::Library(LibraryCommand::Open(Source::Folder(path.to_owned())));
    harness.state_mut().take_commands().contains(&open)
}

#[test]
fn the_menu_button_comes_first_and_opens_the_menus() {
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        let mut harness = bench(os);
        harness.run();
        // First, and then Browser: no mark between them.
        let button = harness.get_by_role_and_label(Role::Button, "Menu");
        let browser = harness.get_by_role_and_label(Role::Button, "Browser");
        assert!(button.rect().right() < browser.rect().left(), "{os:?}");
        assert!(
            harness
                .query_by_role_and_label(Role::Button, "About Apertrust")
                .is_none(),
            "{os:?}"
        );
        // Its tooltip and screen readers give F10 with it.
        assert_eq!(
            button.accesskit_node().data().keyboard_shortcut(),
            Some("F10"),
            "{os:?}"
        );
        button.click();
        harness.run();
        assert!(menu_open(&harness, "Menu"), "{os:?}");
        assert_eq!(focused_name(&harness), "File", "{os:?}");
        // The menus `MENUS` has off the Mac, at its top.
        for title in ["File", "Edit", "Photo", "View", "Help"] {
            assert!(
                harness
                    .query_by_role_and_label(Role::MenuItem, title)
                    .is_some(),
                "{os:?}: {title}"
            );
        }
        assert!(harness.query_by_label("Window").is_none(), "{os:?}");
        // A press of the menu button closes it.
        harness.get_by_role_and_label(Role::Button, "Menu").click();
        harness.run();
        assert!(!menu_open(&harness, "Menu"), "{os:?}");
    }
    // The Mac keeps its native menu bar: no menu button and no mark, Browser first.
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Menu")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "About Apertrust")
            .is_none()
    );
    let bar = toolbar(&harness);
    let first = harness
        .get_all_by_role(Role::Button)
        .filter(|b| bar.contains(b.rect().center()))
        .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .expect("a button");
    assert_eq!(first.accesskit_node().label().as_deref(), Some("Browser"));
    harness.key_press(Key::F10);
    harness.run();
    alt(&mut harness, Key::F, Some("f"));
    assert!(!menu_open(&harness, "Menu"));
}

/// The menu button setting draws the app's icon, by default, or ☰, from the next frame,
/// the button the same to screen readers either way.
#[test]
fn the_menu_button_setting_draws_the_app_s_icon_or_the_menu_at_once() {
    let width = |harness: &Harness<'_, Bench>| {
        harness
            .get_by_role_and_label(Role::Button, "Menu")
            .rect()
            .width()
    };
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    assert_eq!(harness.state().shell.menu_button, MenuButtonStyle::Icon);
    assert_eq!(width(&harness), 41.0);
    let menu = Settings {
        menu_button: MenuButtonStyle::Menu,
        ..Settings::default()
    };
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.follow(&menu, &ctx);
    harness.run();
    assert_eq!(width(&harness), 30.0);
    let button = harness.get_by_role_and_label(Role::Button, "Menu");
    assert_eq!(
        button.accesskit_node().data().has_popup(),
        Some(egui::accesskit::HasPopup::Menu)
    );
    assert_eq!(
        button.accesskit_node().data().keyboard_shortcut(),
        Some("F10")
    );
    // Kept as the shell reports it, and read back so at the next start.
    assert_eq!(
        harness.state().shell.to_settings(&ctx).menu_button,
        MenuButtonStyle::Menu
    );
    let mut again = bench_with(OperatingSystem::Nix, &menu);
    again.run();
    assert_eq!(width(&again), 30.0);
}

#[test]
fn f10_opens_the_menu_at_its_top_and_closes_it() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    harness.key_press(Key::F10);
    harness.run();
    assert!(menu_open(&harness, "Menu"));
    assert_eq!(focused_name(&harness), "File");
    assert!(!menu_open(&harness, "File"));
    harness.key_press(Key::F10);
    harness.run();
    assert!(!menu_open(&harness, "Menu"));
    // Not over a dialog, where the view's keys rest too.
    harness.state_mut().shell.ask(Ask::Settings);
    harness.run();
    harness.key_press(Key::F10);
    harness.run();
    assert!(!menu_open(&harness, "Menu"));
}

#[test]
fn alt_with_a_menu_s_access_key_opens_the_menu_at_that_menu() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    harness.state_mut().forget_sent();
    alt(&mut harness, Key::F, Some("f"));
    assert!(menu_open(&harness, "Menu") && menu_open(&harness, "File"));
    assert_eq!(focused_name(&harness), "Open…");
    // Alt with another opens it at that one instead.
    alt(&mut harness, Key::E, Some("e"));
    assert!(menu_open(&harness, "Edit") && !menu_open(&harness, "File"));
    assert_eq!(focused_name(&harness), "Undo");
    harness.key_press(Key::Escape);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!menu_open(&harness, "Menu"));
    // Neither the press nor its letter reached anything else.
    assert!(harness.state().commands().is_empty());
    assert!(!harness.state().settings_open());
    // A letter no menu has, Alt with Shift or Ctrl, and AltGr, which egui never sees
    // as Alt, open nothing.
    alt(&mut harness, Key::Q, Some("q"));
    alt_with(
        &mut harness,
        Modifiers::ALT | Modifiers::SHIFT,
        Key::F,
        Some("F"),
    );
    alt_with(
        &mut harness,
        Modifiers::ALT | Modifiers::COMMAND,
        Key::F,
        None,
    );
    alt_with(&mut harness, Modifiers::NONE, Key::E, Some("ę"));
    assert!(!menu_open(&harness, "Menu"));
    // An English interface on a Cyrillic layout: Alt+F types а, and F is File's.
    alt(&mut harness, Key::F, Some("а"));
    assert!(menu_open(&harness, "File"));
    harness.key_press(Key::Escape);
    harness.key_press(Key::Escape);
    harness.run();
    // In Ukrainian, Alt with the key that types ф, which egui reports as A, and then,
    // with the menu open, the key that types п, reported as G.
    apertrust_ui::set_locale(&harness.ctx, Locale::Uk);
    harness.run();
    alt(&mut harness, Key::A, Some("ф"));
    assert!(menu_open(&harness, "Меню") && menu_open(&harness, "Файл"));
    alt(&mut harness, Key::G, Some("п"));
    assert!(menu_open(&harness, "Перегляд") && !menu_open(&harness, "Файл"));
    harness.key_press(Key::Escape);
    harness.key_press(Key::Escape);
    harness.run();
    // In Polish, Help's is M, since Plik has P.
    apertrust_ui::set_locale(&harness.ctx, Locale::Pl);
    harness.run();
    alt(&mut harness, Key::M, Some("m"));
    assert!(menu_open(&harness, "Pomoc"));
}

/// The modifiers changed to `modifiers`, as egui-winit reports Alt's press or release, in
/// a frame of its own.
fn modifiers_now(harness: &mut Harness<'_, Bench>, modifiers: Modifiers) {
    let event = egui::Event::ModifiersChanged(modifiers);
    harness.input_mut().events.push(event);
    harness.run();
}

/// Alt pressed and released with nothing between, in one frame, as egui-winit reports it
/// on Windows: each change of the modifiers, then Alt's own key.
fn alt_alone(harness: &mut Harness<'_, Bench>) {
    let alt = |pressed, modifiers| egui::Event::Key {
        key: Key::AltLeft,
        physical_key: Some(Key::AltLeft),
        pressed,
        repeat: false,
        modifiers,
    };
    let events = &mut harness.input_mut().events;
    events.push(egui::Event::ModifiersChanged(Modifiers::ALT));
    events.push(alt(true, Modifiers::ALT));
    events.push(egui::Event::ModifiersChanged(Modifiers::NONE));
    events.push(alt(false, Modifiers::NONE));
    harness.run();
}

#[test]
fn alt_alone_opens_the_menu_at_its_top_on_windows() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    alt_alone(&mut harness);
    assert!(menu_open(&harness, "Menu"));
    assert_eq!(focused_name(&harness), "File");
    assert!(!menu_open(&harness, "File"));
    // Alt alone again, its press and its release in frames of their own, closes it.
    modifiers_now(&mut harness, Modifiers::ALT);
    assert!(menu_open(&harness, "Menu"));
    modifiers_now(&mut harness, Modifiers::NONE);
    assert!(!menu_open(&harness, "Menu"));
}

#[test]
fn alt_alone_opens_nothing_on_linux_or_the_mac() {
    for os in [OperatingSystem::Nix, OperatingSystem::Mac] {
        let mut harness = bench(os);
        harness.run();
        alt_alone(&mut harness);
        assert!(!menu_open(&harness, "Menu"), "{os:?}");
    }
}

#[test]
fn alt_alone_opens_nothing_over_a_dialog() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    // Settings, a modal window, which keeps the main window's ModifiersChanged.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    harness.run();
    assert!(harness.state().settings_open());
    alt_alone(&mut harness);
    assert!(!menu_open(&harness, "Menu"));
}

#[test]
fn alt_with_an_access_key_still_opens_its_menu_on_windows() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    modifiers_now(&mut harness, Modifiers::ALT);
    alt(&mut harness, Key::F, Some("f"));
    assert!(menu_open(&harness, "Menu") && menu_open(&harness, "File"));
    assert_eq!(focused_name(&harness), "Open…");
    // Alt's release that follows opens or closes nothing more.
    modifiers_now(&mut harness, Modifiers::NONE);
    assert!(menu_open(&harness, "Menu") && menu_open(&harness, "File"));
    assert_eq!(focused_name(&harness), "Open…");
}

/// Alt with an arrow is the app's on Windows, never a slider's, as Alt+↓ moves a focused
/// header down its list; it opens no menu.
#[test]
fn alt_with_an_arrow_keeps_its_action_and_opens_nothing() {
    let order = |harness: &Harness<'_, Bench>| {
        let workspace = &harness.state().shell.workspace;
        let tab = workspace.shown.tab(workspace.panel_tab).expect("a tab");
        tab.order.clone()
    };
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    let before = order(&harness);
    let first = harness.get_by_role_and_label(Role::Button, "Exposure");
    first.focus();
    harness.run();
    // Alt's press, the arrow's press and release, and Alt's release, as egui-winit sends
    // them: the arrow between keeps the release from opening the menu.
    modifiers_now(&mut harness, Modifiers::ALT);
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    harness.run();
    assert_ne!(order(&harness), before);
    modifiers_now(&mut harness, Modifiers::NONE);
    assert!(!menu_open(&harness, "Menu"));
    let header = harness.get_by_role_and_label(Role::Button, "Exposure");
    assert!(header.is_focused());
}

#[test]
fn the_zoom_menu_shows_the_keys_of_its_entries_actions() {
    let tr = Translator::new(Locale::EnGb);
    for os in [OperatingSystem::Mac, OperatingSystem::Nix] {
        let keymap = Keymap::defaults(registry(), os);
        let keys: Vec<_> = ZOOM_MENU
            .iter()
            .map(|(_, id)| keymap.tip(*id, os, &tr))
            .collect();
        // Small has none; Fit, Zoom in and Zoom out have Ctrl+0, Ctrl+= and Ctrl+−,
        // Cmd on the Mac; Z for 100%.
        let command = if os == OperatingSystem::Mac {
            "Cmd"
        } else {
            "Ctrl"
        };
        let ctrl = |key: &str| Some(format!("{command}+{key}"));
        let expected = [None, ctrl("0"), Some("Z".to_owned()), ctrl("="), ctrl("−")];
        assert_eq!(keys, expected, "{os:?}");
    }
}

#[test]
fn the_menu_shows_each_item_as_the_registry_has_it() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.zoom.room = Some(zoom::Room {
        extent: [6000, 4000],
        bounds: (2400, 1600),
    });
    harness.run();
    alt(&mut harness, Key::F, Some("f"));
    let item = Role::MenuItem;
    let check = Role::MenuItemCheckBox;
    let keys = |keys: &str| Some(keys.to_owned());
    assert_eq!(
        menu_line(&harness, item, "Open…"),
        (true, keys("Ctrl+O"), None)
    );
    // Built and able to run, with a photo open: enabled, with its key.
    assert_eq!(
        menu_line(&harness, item, "Export…"),
        (true, keys("Ctrl+E"), None)
    );
    assert_eq!(
        menu_line(&harness, item, "Quit"),
        (true, keys("Ctrl+Q"), None)
    );
    // Full screen and the Tools panel's tabs are checked as they are.
    alt(&mut harness, Key::V, Some("v"));
    assert_eq!(
        menu_line(&harness, check, "Full Screen"),
        (true, keys("F11"), Some(Toggled::False))
    );
    // The photo's zoom first, with its keys: at Fit, both steps, Fit checked and 100%
    // not.
    assert_eq!(
        menu_line(&harness, item, "Zoom In"),
        (true, keys("Ctrl+="), None)
    );
    assert_eq!(
        menu_line(&harness, item, "Zoom Out"),
        (true, keys("Ctrl+−"), None)
    );
    assert_eq!(
        menu_line(&harness, check, "Zoom to Fit"),
        (true, keys("Ctrl+0"), Some(Toggled::True))
    );
    assert_eq!(
        menu_line(&harness, check, "Zoom to 100%"),
        (true, keys("Z"), Some(Toggled::False))
    );
    // Then Clipping Warnings, with its key J, unchecked while the overlays are off.
    assert_eq!(
        menu_line(&harness, check, "Clipping Warnings"),
        (true, keys("J"), Some(Toggled::False))
    );
    // Then, past Guides, Sort By, its checks the Browser's sort, resting with no photos
    // shown.
    for _ in 0..6 {
        harness.key_press(Key::ArrowDown);
    }
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert!(menu_open(&harness, "Sort By"));
    assert_eq!(
        menu_line(&harness, check, "Capture Time"),
        (false, None, Some(Toggled::True))
    );
    assert_eq!(
        menu_line(&harness, check, "Descending"),
        (false, None, Some(Toggled::False))
    );
    // Show labels after Thumbnail Size, checked while the captions show.
    assert_eq!(
        menu_line(&harness, check, "Show Labels"),
        (false, None, Some(Toggled::True))
    );
    // Past Browser Position, Tools Panel Position and Collections.
    harness.key_press(Key::ArrowLeft);
    for _ in 0..6 {
        harness.key_press(Key::ArrowDown);
    }
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert!(menu_open(&harness, "Tools Panel Tab"));
    // The tabs by name, the one shown checked: Adjust, the Photos tab the first, built.
    assert_eq!(menu_line(&harness, check, "Adjust").2, Some(Toggled::True));
    let photos = menu_line(&harness, check, "Photos");
    assert_eq!(photos.2, Some(Toggled::False));
    assert!(photos.0);
    // Reset is disabled while the photo is as it opened.
    harness.key_press(Key::Escape);
    harness.run();
    alt(&mut harness, Key::E, Some("e"));
    assert!(!menu_line(&harness, item, "Reset").0);
}

/// File › Close: Ctrl+W on Windows and Linux, and the menu button's File › Close, with
/// something open; with nothing open, on the start window, Ctrl+W rests.
#[test]
fn close_runs_by_ctrl_w_and_from_the_drawn_file_menu_with_something_open() {
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        let close = |harness: &mut Harness<'_, Bench>| {
            harness
                .state_mut()
                .take_commands()
                .contains(&Command::Close)
        };
        // Nothing open: the start window, where Ctrl+W rests, closing nothing.
        let mut harness = bench(os);
        harness.run();
        harness.state_mut().close();
        harness.run();
        harness.state_mut().forget_sent();
        press_in_frame(&mut harness, Modifiers::COMMAND, Key::W);
        harness.step();
        assert!(
            !commanded(&harness, &egui::ViewportCommand::Close),
            "{os:?}"
        );
        assert!(!close(&mut harness), "{os:?}: nothing open");
        // A photo open.
        let mut harness = bench(os);
        harness.run();
        harness.key_press_modifiers(Modifiers::COMMAND, Key::W);
        harness.run();
        assert!(close(&mut harness), "{os:?}");
        let mut harness = bench(os);
        harness.run();
        alt(&mut harness, Key::F, Some("f"));
        harness
            .get_by_role_and_label(Role::MenuItem, "Close")
            .click();
        harness.run();
        assert!(close(&mut harness), "{os:?}");
    }
}

/// The menu button's File › Open Recent: the recents by label, a choice asking for its
/// folder, a missing one disabled, and Clear Menu emptying the list, after which Clear
/// Menu alone is there, disabled.
#[test]
fn the_drawn_open_recent_opens_a_recent_and_clear_menu_empties_it() {
    let mut harness = bench(OperatingSystem::Nix);
    let (wedding, gone) = (
        PathBuf::from("/photos/Wedding"),
        PathBuf::from("/photos/Gone"),
    );
    harness.state_mut().shell.remember_folder(gone.clone());
    harness.state_mut().shell.remember_folder(wedding.clone());
    let recents = &mut harness.state_mut().shell.recents;
    recents.mark(recents::OpenKind::Folder, &gone, false);
    harness.run();
    let open_recent = |harness: &mut Harness<'_, Bench>| {
        alt(harness, Key::F, Some("f"));
        harness.key_press(Key::ArrowDown);
        harness.key_press(Key::ArrowDown);
        harness.key_press(Key::ArrowRight);
        harness.run();
        assert!(menu_open(harness, "Open Recent"));
    };
    open_recent(&mut harness);
    let item = Role::MenuItem;
    assert!(menu_line(&harness, item, "Folder: Wedding").0);
    assert!(
        !menu_line(&harness, item, "Folder: Gone").0,
        "missing: disabled"
    );
    harness
        .get_by_role_and_label(item, "Folder: Wedding")
        .click();
    harness.run();
    assert!(opens_folder(&mut harness, &wedding));
    open_recent(&mut harness);
    harness.get_by_role_and_label(item, "Clear Menu").click();
    harness.run();
    assert_eq!(harness.state().shell.recents.entries().count(), 0);
    open_recent(&mut harness);
    assert!(harness.query_by_label("Folder: Wedding").is_none());
    assert!(
        !menu_line(&harness, item, "Clear Menu").0,
        "nothing to clear"
    );
}

/// The menu button's Open Recent, open while the recents reorder, as a slow open
/// landing does: its first item opens the folder it shows, not the one now first.
#[test]
fn a_choice_in_the_drawn_open_recent_opens_what_it_showed_though_the_list_changed() {
    let mut harness = bench(OperatingSystem::Nix);
    let (older, newer) = (
        PathBuf::from("/photos/Older"),
        PathBuf::from("/photos/Newer"),
    );
    harness.state_mut().shell.remember_folder(older.clone());
    harness.state_mut().shell.remember_folder(newer.clone());
    harness.run();
    alt(&mut harness, Key::F, Some("f"));
    harness.key_press(Key::ArrowDown);
    harness.key_press(Key::ArrowDown);
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert!(menu_open(&harness, "Open Recent"));
    harness.state_mut().shell.remember_folder(older);
    harness.run();
    assert!(menu_open(&harness, "Open Recent"));
    harness
        .get_by_role_and_label(Role::MenuItem, "Folder: Newer")
        .click();
    harness.run();
    assert!(opens_folder(&mut harness, &newer));
}

#[test]
fn a_choice_in_the_menu_runs_its_action_once() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    alt(&mut harness, Key::E, Some("e"));
    harness
        .get_by_role_and_label(Role::MenuItem, "Settings")
        .click();
    harness.run();
    assert!(!menu_open(&harness, "Menu"));
    let opened = |harness: &Harness<'_, Bench>| harness.state().host.0.borrow().settings.len();
    assert_eq!(opened(&harness), 1);
    assert!(harness.state().settings_open());
    harness.run_steps(10);
    assert_eq!(opened(&harness), 1);
    // From the keys too: Enter on File's first item opens the open dialog, once, once
    // Settings has gone.
    harness.state().host.gone(None);
    harness.run();
    alt(&mut harness, Key::F, Some("f"));
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(opened(&harness), 1);
    assert_eq!(harness.state().stand.person().asked.len(), 1);
    // A disabled item does nothing.
    harness.state().stand.person().answer = Some(None);
    harness.run();
    harness.state_mut().forget_sent();
    // Edit's Undo, with no step to take back.
    alt(&mut harness, Key::E, Some("e"));
    let disabled = (harness.get_all_by_role(Role::MenuItem))
        .find(|item| item.accesskit_node().is_disabled())
        .expect("a disabled item");
    disabled.click();
    harness.run();
    assert_eq!(harness.state().commands(), vec![], "no Undo sent");
    assert_eq!(opened(&harness), 1);
    assert_eq!(harness.state().stand.person().asked.len(), 1);
}

#[test]
fn a_key_that_runs_an_action_closes_the_menu_and_a_dialog_keeps_the_focus() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    alt(&mut harness, Key::F, Some("f"));
    assert!(menu_open(&harness, "File"));
    // Ctrl+, opens Settings over it: the menu closes, and Escape in Settings' window
    // closes the dialog (its keys, held in `dialog_host`'s tests), as the host reports.
    press(&harness, Modifiers::COMMAND, Key::Comma, Key::Comma);
    harness.run();
    assert!(harness.state().settings_open());
    assert!(!menu_open(&harness, "Menu"));
    harness.state().host.gone(None);
    harness.run();
    assert!(!harness.state().settings_open());
    // F11 runs Full screen and closes it too, giving the focus back to what had it.
    harness.get_by_role_and_label(Role::Button, "Menu").focus();
    harness.run();
    alt(&mut harness, Key::V, Some("v"));
    assert!(menu_open(&harness, "View"));
    assert_ne!(focused_name(&harness), "Menu");
    harness.key_press(Key::F11);
    harness.run();
    assert!(!menu_open(&harness, "Menu"));
    assert_eq!(focused_name(&harness), "Menu");
    // A dialog however opened closes it.
    harness.key_press(Key::F10);
    harness.run();
    assert!(menu_open(&harness, "Menu"));
    let ctx = harness.ctx.clone();
    harness.state_mut().answer(Ask::Settings, &ctx);
    harness.run();
    assert!(!menu_open(&harness, "Menu"));
}

/// View › Tools Panel Tab, opened on the menu button's menu: the tabs' names as the menu
/// lists them, with the check mark and the key of each, and whether it can be chosen.
fn tab_menu_lines(harness: &mut Harness<'_, Bench>) -> Vec<(String, bool, Option<String>, bool)> {
    alt(harness, Key::V, Some("v"));
    harness
        .get_by_role_and_label(Role::MenuItem, "Tools Panel Tab")
        .click();
    harness.run();
    assert!(menu_open(harness, "Tools Panel Tab"));
    (harness.get_all_by_role(Role::MenuItemCheckBox))
        .filter_map(|node| {
            let node = node.accesskit_node();
            let name = node.label()?;
            let on = node.toggled() == Some(Toggled::True);
            let keys = node.data().keyboard_shortcut().map(str::to_owned);
            Some((name.to_string(), !node.is_disabled(), keys, on))
        })
        .collect()
}

/// The names of the tabs View › Tools Panel Tab lists in `lines`, which also holds the
/// other check items of View, in the order the menu draws them.
fn tab_names_in(lines: &[(String, bool, Option<String>, bool)], tabs: &[&str]) -> Vec<String> {
    lines
        .iter()
        .filter(|line| tabs.contains(&line.0.as_str()))
        .map(|line| line.0.clone())
        .collect()
}

/// View › Tools Panel Tab lists one item for each tab of the workspace shown, by the tab's
/// name, none past its last: the Complete workspace's seven, and after View › Workspace
/// switches to Essentials, its six, which lack Raw. Each keeps the key of its place, and
/// no item reads "Tools Panel Tab 1" to "Tools Panel Tab 12".
#[test]
fn the_tools_panel_tab_menu_lists_the_tabs_of_the_workspace_shown_by_name() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    let every = [
        "Photos", "Adjust", "Detail", "Geometry", "Effects", "Raw", "History",
    ];
    let lines = tab_menu_lines(&mut harness);
    assert_eq!(tab_names_in(&lines, &every), every);
    let line = |name: &str| {
        lines
            .iter()
            .find(|line| line.0 == name)
            .expect(name)
            .clone()
    };
    // Adjust, which Complete opens on, is checked; the first five tabs have their keys.
    assert_eq!(
        line("Adjust"),
        ("Adjust".to_owned(), true, Some("Ctrl+2".to_owned()), true)
    );
    assert_eq!(line("Photos").2.as_deref(), Some("Ctrl+1"));
    assert_eq!(line("Effects").2.as_deref(), Some("Ctrl+5"));
    assert_eq!(line("Raw").2, None);
    for n in 1..=12 {
        let old = format!("Tools Panel Tab {n}");
        assert!(harness.query_by_label(&old).is_none(), "{old}");
    }
    harness.key_press(Key::Escape);
    harness.key_press(Key::Escape);
    harness.run();
    // Another workspace with fewer tabs: its own, and each place's key as before.
    let ctx = harness.ctx.clone();
    let shell = &mut harness.state_mut().shell;
    let now = shell.state(&ctx, false, false);
    shell.run(actions::workspace(workspaces::ESSENTIALS), &now, &ctx, &[]);
    harness.run();
    let lines = tab_menu_lines(&mut harness);
    let essentials = [
        "Photos", "Adjust", "Detail", "Geometry", "Effects", "History",
    ];
    assert_eq!(tab_names_in(&lines, &every), essentials);
    let line = |name: &str| {
        lines
            .iter()
            .find(|line| line.0 == name)
            .expect(name)
            .clone()
    };
    assert_eq!(line("Photos").2.as_deref(), Some("Ctrl+1"));
    assert_eq!(line("History").2, None);
}

/// Each item of View › Tools Panel Tab opens its tab: History's, the last of Essentials,
/// is the sixth place, not Complete's seventh.
#[test]
fn an_item_of_the_tools_panel_tab_menu_opens_the_tab_it_names() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    let ctx = harness.ctx.clone();
    let shell = &mut harness.state_mut().shell;
    let now = shell.state(&ctx, false, false);
    shell.run(actions::workspace(workspaces::ESSENTIALS), &now, &ctx, &[]);
    harness.run();
    tab_menu_lines(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "History")
        .click();
    harness.run();
    let shell = &harness.state().shell;
    assert_eq!(shell.workspace.shown.id, workspaces::ESSENTIALS);
    let history = shell.workspace.shown.position("history").expect("History");
    assert_eq!(history, 5);
    assert_eq!(shell.workspace.panel_tab, history);
}
