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

//! The Browser's selection: Previous Selection and its empty space's menu.

use super::*;

/// The shell with the Browser of the folder `/photos`, `a.ARW` to `e.ARW`, drawn from
/// the app's mirror as [`App::browser`] draws it, on Linux: the keys read first, the
/// Toolbar, whose ☰ holds Select, the Browser with its own menu, then what the keys,
/// the menus and the Browser asked for, sent through `selection` as the app sends it.
/// The test answers as the session, telling the mirror.
struct Browsing {
    shell: Shell,
    mirror: Mirror,
    waiting: Option<selection::Waiting>,
    sent: Vec<Command>,
}

fn browsing() -> Harness<'static, Browsing> {
    let (mut mirror, mut sent) = (crate::testing::mirror::mirror(), Vec::new());
    let folder = PathBuf::from("/photos");
    open_folder(folder.clone(), &mut mirror, &mut sender(&mut sent));
    mirror.apply(folder_opened(1, &folder));
    let names = ["a.ARW", "b.ARW", "c.ARW", "d.ARW", "e.ARW"];
    mirror.apply(listed(1, &names, true));
    Harness::builder()
        .with_size(egui::vec2(1000.0, 300.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            registry_keys_only(ctx);
        })
        .build_ui_state(
            |ui, browsing: &mut Browsing| {
                let ctx = ui.ctx().clone();
                // As `App::shell_state` reads the selection and the photos shown.
                let state = |ctx: &egui::Context, browsing: &Browsing| State {
                    select: selection::selectable(&browsing.mirror),
                    shown: !browsing.mirror.folder.order().is_empty(),
                    ..browsing.shell.state(ctx, false, false)
                };
                let now = state(&ctx, browsing);
                let keys =
                    actions::read(&ctx, &browsing.shell.registry, &browsing.shell.keymap, &now);
                browsing.shell.close_menu(&keys.pressed);
                let top = (browsing.shell).toolbar(ui, &now, SaveState::None, None, None, &[]);
                let mut run = keys.pressed;
                if let Some(FromToolbar::Action(id)) = top {
                    run.push(id);
                }
                run.extend(browsing.shell.popups(&ctx));
                let mirror = &browsing.mirror;
                let folder::Folder::Open(listing) = &mirror.folder.folder else {
                    unreachable!("the folder stays open");
                };
                let order = mirror.folder.order();
                let paths: Vec<PathBuf> = (order.iter())
                    .map(|&i| listing.path.join(&listing.photos[i].name))
                    .collect();
                let thumb = |i: usize| Thumb {
                    name: &listing.photos[order[i]].name,
                    edited: false,
                    status: None,
                    selected: mirror.is_selected(&paths[i]),
                    picture: None,
                    no_preview: false,
                    rating: None,
                };
                let (selected, total) = browser_count(mirror);
                let output = Browser::new(order.len(), mirror.folder.active_shown(), thumb)
                    .count(selected, total)
                    .show(ui);
                let (id, now) = (ui.make_persistent_id("browser menu"), state(&ctx, browsing));
                let keymap = &browsing.shell.keymap;
                let registry = &browsing.shell.registry;
                run.extend(browser_menu(
                    &ctx,
                    id,
                    output.space_menu,
                    registry,
                    keymap,
                    &now,
                ));
                for id in run {
                    let state = state(&ctx, browsing);
                    let send = &mut sender(&mut browsing.sent);
                    match browsing.shell.run(id, &state, &ctx, &[]) {
                        Some(Command::Selection(command)) => {
                            let (waiting, mirror) = (&mut browsing.waiting, &mut browsing.mirror);
                            selection::edit(command, waiting, mirror, send);
                        }
                        Some(command) => {
                            send(command);
                        }
                        None => {}
                    }
                }
                {
                    let send = &mut sender(&mut browsing.sent);
                    let (waiting, mirror) = (&mut browsing.waiting, &mut browsing.mirror);
                    if let Some(action) = output.action {
                        selection::browse(action, &paths, false, waiting, mirror, send);
                    }
                    selection::open_first(waiting, mirror, send);
                }
                let now = state(&ctx, browsing);
                browsing.shell.open_menu(&ctx, &now);
            },
            Browsing {
                shell: Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix),
                mirror,
                waiting: None,
                sent,
            },
        )
}

impl Browsing {
    /// The session tells `photos` selected, `active` active, and `previous` whether it
    /// keeps an earlier selection, through every command sent.
    fn told(&mut self, photos: &[&str], active: Option<&str>, previous: bool) {
        let at = |name: &str| PathBuf::from("/photos").join(name);
        self.mirror
            .apply(Event::Selection(apertrust_engine::session::Selection {
                photos: photos.iter().map(|name| at(name)).collect(),
                active: active.map(at),
                previous,
                through: self.sent.len() as u64,
            }));
    }
}

/// Select › Previous Selection, from the ☰'s menu and on Ctrl+Shift+D: disabled while
/// the session keeps no earlier selection, the first photo opened included; after a click on the Browser's empty space
/// drops one, it sends `Previous`, and once the session tells it, the browser bar's
/// count, the cells' rings and the active photo, opened under the command's number,
/// come back; again, it goes forward to none.
#[test]
fn previous_selection_brings_back_a_selection_a_click_on_empty_space_dropped() {
    use apertrust_engine::session::SelectionCommand;

    let selected = |harness: &Harness<'_, Browsing>, name: &str| {
        harness.get_by_label(name).accesskit_node().is_selected()
    };
    let item = |harness: &mut Harness<'_, Browsing>| {
        // F10, then down past File, Edit and Photo to Select, and into it.
        harness.key_press(Key::F10);
        harness.run();
        for _ in 0..3 {
            harness.key_press(Key::ArrowDown);
        }
        harness.key_press(Key::ArrowRight);
        harness.run();
        let item = harness.get_by_role_and_label(Role::MenuItem, "Previous selection");
        let node = item.accesskit_node();
        (
            node.is_disabled(),
            node.data().keyboard_shortcut().map(str::to_owned),
        )
    };
    let ctrl_shift = Modifiers::CTRL | Modifiers::COMMAND | Modifiers::SHIFT;
    let mut harness = browsing();
    harness.state_mut().told(&[], None, false);
    harness.run();
    let shortcut = Some("Ctrl+Shift+D".to_owned());
    assert_eq!(item(&mut harness), (true, shortcut.clone()));
    harness.key_press(Key::Escape);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        harness.query_by_role(Role::MenuItem).is_none(),
        "the menu closed"
    );
    let before = harness.state().sent.len();
    harness.key_press_modifiers(ctrl_shift, Key::D);
    harness.run();
    assert_eq!(harness.state().sent.len(), before, "nothing earlier");

    // b, the first photo opened, leaves nothing to go back to, as the session tells it:
    // still disabled.
    let b = PathBuf::from("/photos/b.ARW");
    let browsing = harness.state_mut();
    open_listed(
        b.clone(),
        &mut browsing.mirror,
        &mut sender(&mut browsing.sent),
    );
    harness.state_mut().told(&["b.ARW"], Some("b.ARW"), false);
    harness.run();
    assert_eq!(item(&mut harness), (true, shortcut.clone()));
    harness.key_press(Key::Escape);
    harness.key_press(Key::Escape);
    harness.run();
    let before = harness.state().sent.len();
    harness.key_press_modifiers(ctrl_shift, Key::D);
    harness.run();
    assert_eq!(harness.state().sent.len(), before, "nothing earlier");
    // Three selected, b active, then a click on empty space after the last cell.
    harness
        .state_mut()
        .told(&["a.ARW", "b.ARW", "c.ARW"], Some("b.ARW"), true);
    harness.run();
    let list = harness.get_by_role_and_label(Role::List, "Browser").rect();
    let last = harness.get_by_label("e.ARW").rect();
    let empty = egui::pos2(list.right() - 2.0, last.center().y);
    harness.hover_at(empty);
    harness.run();
    harness.event(egui::Event::PointerButton {
        pos: empty,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos: empty,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    let clear = Command::Selection(SelectionCommand::Clear);
    assert_eq!(harness.state().sent.last(), Some(&clear));
    harness.state_mut().told(&[], None, true);
    harness.run();
    assert_eq!(selected(&harness, "b.ARW"), Some(false));
    assert!(matches!(harness.state().mirror.photo, PhotoState::None));

    // Ctrl+Shift+D: the three, b open again under its number.
    harness.key_press_modifiers(ctrl_shift, Key::D);
    harness.run();
    let previous = Command::Selection(SelectionCommand::Previous);
    assert_eq!(harness.state().sent.last(), Some(&previous));
    let number = harness.state().sent.len() as u64;
    harness
        .state_mut()
        .told(&["a.ARW", "b.ARW", "c.ARW"], Some("b.ARW"), true);
    harness.run();
    assert!(matches!(&harness.state().mirror.photo,
        PhotoState::Opening { path, open } if *path == b && *open == number));
    let count = harness.get_by_label("3 of 5 photos selected");
    assert_eq!(count.accesskit_node().role(), Role::Label);
    for (name, is) in [
        ("a.ARW", true),
        ("b.ARW", true),
        ("c.ARW", true),
        ("d.ARW", false),
    ] {
        assert_eq!(selected(&harness, name), Some(is), "{name}");
    }

    // The menu's item, enabled: forward again, to none, b closed.
    assert_eq!(item(&mut harness), (false, shortcut));
    harness
        .get_by_role_and_label(Role::MenuItem, "Previous selection")
        .click();
    harness.run();
    assert_eq!(harness.state().sent.last(), Some(&previous));
    harness.state_mut().told(&[], None, true);
    harness.run();
    assert!(matches!(harness.state().mirror.photo, PhotoState::None));
    assert_eq!(selected(&harness, "a.ARW"), Some(false));
    assert!(harness.query_by_label("3 of 5 photos selected").is_none());
}

/// Decision 91: a right-click on the Browser's empty space, after the last cell, opens
/// its own menu, named Browser: Select All and Select None send the session's commands
/// as Select's items do, each enabled where it would change the selection, and the
/// browser bar's options follow them. Shift+F10 on the browser bar's Sort, no cell
/// focused, opens it, the focus going back to Sort as it closes; on a focused cell it
/// opens no Browser menu.
#[test]
fn the_browser_s_empty_space_opens_its_own_menu_whose_select_items_act() {
    use apertrust_engine::session::SelectionCommand;

    let menu = |harness: &Harness<'_, Browsing>| {
        harness
            .query_by_role_and_label(Role::Menu, "Browser")
            .is_some()
    };
    let enabled = |harness: &Harness<'_, Browsing>, name: &str| {
        let menu = harness.get_by_role_and_label(Role::Menu, "Browser");
        !menu.get_by_label(name).accesskit_node().is_disabled()
    };
    let mut harness = browsing();
    harness.state_mut().told(&[], None, false);
    harness.run();
    let last = harness.get_by_label("e.ARW").rect();
    let after = egui::pos2(last.right() + 40.0, last.center().y);
    right_click_at(&mut harness, after);
    assert!(menu(&harness));
    assert!(enabled(&harness, "Select all"));
    assert!(!enabled(&harness, "Select none"), "nothing to clear");
    assert!(enabled(&harness, "Show labels"));
    assert!(enabled(&harness, "Position"));
    harness
        .get_by_role_and_label(Role::MenuItem, "Select all")
        .click();
    harness.run();
    let all = Command::Selection(SelectionCommand::All);
    assert_eq!(harness.state().sent.last(), Some(&all));
    assert!(!menu(&harness), "it closed");

    // Every photo selected, b active: Select None clears them.
    let names = ["a.ARW", "b.ARW", "c.ARW", "d.ARW", "e.ARW"];
    harness.state_mut().told(&names, Some("b.ARW"), true);
    harness.run();
    right_click_at(&mut harness, after);
    assert!(!enabled(&harness, "Select all"), "every photo selected");
    harness
        .get_by_role_and_label(Role::MenuItem, "Select none")
        .click();
    harness.run();
    let clear = Command::Selection(SelectionCommand::Clear);
    assert_eq!(harness.state().sent.last(), Some(&clear));

    // From the keys on Sort; Escape gives Sort the focus back.
    harness.get_by_role_and_label(Role::Button, "Sort").focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F10);
    harness.run();
    assert!(menu(&harness));
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!menu(&harness));
    let sort = harness.get_by_role_and_label(Role::Button, "Sort");
    assert!(
        sort.accesskit_node().is_focused(),
        "the focus is back on Sort"
    );
    // A focused cell's keys are its photo's, never the Browser's.
    harness.get_by_label("c.ARW").focus();
    harness.run();
    harness.key_press(Key::Menu);
    harness.run();
    assert!(!menu(&harness));
}
