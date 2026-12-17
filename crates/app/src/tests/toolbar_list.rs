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

//! The Toolbar as a workspace's list.

use super::*;

/// The Toolbar draws the workspace's list, what this build lacks skipped, and switching
/// workspace switches it (decision 92).
#[test]
fn the_toolbar_is_the_workspace_s_list_and_switches_with_it() {
    let folder = crate::testing::settings::Folder::new("toolbar-switching");
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    assert!(on_toolbar(&harness, "Import…").is_some());
    let list = [
        "settings",
        "a-newer-build-s",
        "undo",
        "flexible-space",
        "save-state",
    ];
    show_toolbar(&mut harness, &folder, &list);
    for gone in ["Import…", "Export…", "Copy edit"] {
        assert!(on_toolbar(&harness, gone).is_none(), "{gone}");
    }
    assert!(harness.query_by_role(Role::RadioGroup).is_none(), "no well");
    let bar = toolbar(&harness);
    let settings = harness
        .get_by_role_and_label(Role::Button, "Settings")
        .rect();
    assert!(settings.left() < harness.get_by_label("Undo").rect().left());
    assert!(bar.contains(settings.center()));
    // The list as the file holds it, the id this build lacks kept.
    assert_eq!(harness.state().shell.workspace.shown.toolbar(), list);
    (harness.get_by_role_and_label(Role::Button, "Settings")).click();
    harness.run();
    let opened = harness.state().host.0.borrow().settings.len();
    assert_eq!(opened, 1, "Settings runs its action");
    harness
        .state_mut()
        .shell
        .switch_workspace(workspaces::COMPLETE);
    harness.run();
    assert!(on_toolbar(&harness, "Import…").is_some());
    assert!((harness.query_by_role_and_label(Role::Button, "Settings")).is_none());
    well(&harness);
}

/// The Toolbar's Copy edit and Apply edit are enabled exactly when their actions can
/// run (`styles::can_copy`, `styles::can_apply`); Apply edit's tooltip says what it
/// applies, and with several photos selected its name says how many.
#[test]
fn the_toolbar_s_copy_and_apply_are_enabled_exactly_when_they_can_run() {
    use crate::testing::mirror::{photo, report};
    use apertrust_engine::session::Selection;
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    let enabled = |harness: &Harness<'static, Bench>, name: &str| {
        let button = on_toolbar(harness, name).expect("drawn");
        !button.accesskit_node().is_disabled()
    };
    // No photo, nothing copied.
    assert!(!enabled(&harness, "Copy edit") && !enabled(&harness, "Apply edit"));
    // A live photo whose edit touches Exposure: copied, but not onto itself.
    let m = &mut harness.state_mut().mirror;
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(1.0, 1)));
    let from = m.photo.asked().expect("open").to_owned();
    harness.run();
    assert!(enabled(&harness, "Copy edit") && !enabled(&harness, "Apply edit"));
    let copied = |harness: &Harness<'static, Bench>, from: &Path| {
        let m = &harness.state().mirror;
        styles::Copied::new(from, m.tools(), &m.values.tools)
    };
    let source = copied(&harness, &from);
    assert_eq!(source.tools.len(), 1);
    harness.state_mut().shell.copied = Some(source);
    harness.run();
    assert!(!enabled(&harness, "Apply edit"));
    // Another photo's edit: Apply edit runs its intent, and its tooltip names that
    // photo and how many tools it holds.
    let other = copied(&harness, Path::new("/photos/IMG_2041.ARW"));
    harness.state_mut().shell.copied = Some(other);
    harness.run();
    assert!(enabled(&harness, "Apply edit"));
    on_toolbar(&harness, "Apply edit").expect("drawn").hover();
    harness.run();
    let tip = "Apply edit (Shift+Cmd+V)\nCopied from IMG_2041.ARW: 1 tool";
    assert!(harness.query_by_label(tip).is_some(), "{tip}");
    harness.state_mut().forget_sent();
    let button = on_toolbar(&harness, "Apply edit").expect("drawn");
    let says = button.accesskit_node().description();
    assert_eq!(says.as_deref(), Some("Copied from IMG_2041.ARW: 1 tool"));
    button.click();
    harness.run();
    let commands = harness.state().commands();
    let apply = commands
        .iter()
        .any(|c| matches!(c, Command::ApplyEdit { .. }));
    assert!(apply, "applied: {commands:?}");
    // Several selected: named by how many photos it applies to, the photo copied from
    // among them.
    let paths: Vec<PathBuf> = ["a", "b", "c"]
        .map(|name| PathBuf::from(format!("/photos/{name}.ARW")))
        .to_vec();
    let m = &mut harness.state_mut().mirror;
    m.folder.alone(2, paths.clone());
    m.apply(Event::Selection(Selection {
        photos: paths,
        active: Some(from.clone()),
        previous: false,
        through: 1,
    }));
    harness.state_mut().shell.copied = Some(copied(&harness, &from));
    harness.run();
    assert!(enabled(&harness, "Apply Edit to 3 Photos"));
    // Nothing copied: no line, and disabled.
    harness.state_mut().shell.copied = None;
    harness.run();
    let button = on_toolbar(&harness, "Apply Edit to 3 Photos").expect("drawn");
    assert!(button.accesskit_node().is_disabled());
    let says = button.accesskit_node().description().unwrap_or_default();
    assert!(!says.contains("Copied from"), "{says}");
}

/// F6 into the Toolbar lands on its list's first control; with nothing focusable in it,
/// F6 skips it for the next region (decision 92).
#[test]
fn f6_lands_on_the_list_s_first_control_or_skips_an_empty_toolbar() {
    let folder = crate::testing::settings::Folder::new("toolbar-f6");
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    show_toolbar(&mut harness, &folder, &["settings", "undo"]);
    harness.key_press(Key::F6);
    harness.run();
    assert_eq!(focused_name(&harness), "Settings");
    let folder = crate::testing::settings::Folder::new("toolbar-f6-empty");
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    show_toolbar(&mut harness, &folder, &[]);
    harness.key_press(Key::F6);
    harness.run();
    let bar = toolbar(&harness);
    let focused = harness.get_by(|node| node.is_focused()).rect();
    assert!(focused.top() >= bar.bottom(), "{focused:?} in {bar:?}");
}

/// With nothing focusable in the Toolbar, Tab and Shift+Tab pass over it as F6 does: from
/// the viewer bar's first control back to the Browser's last, and on again.
#[test]
fn tab_skips_an_empty_toolbar() {
    let folder = crate::testing::settings::Folder::new("toolbar-tab-empty");
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    show_toolbar(&mut harness, &folder, &[]);
    harness.key_press(Key::F6);
    harness.run();
    assert_eq!(focused_name(&harness), "Proof margin");
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert_eq!(focused_name(&harness), "Browser width");
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(focused_name(&harness), "Proof margin");
}

/// The menu button is no item of the list (decision 92): a list without `menu-button`
/// still draws it first on Linux, and F10 and Alt with an access key open the menus
/// from it.
#[test]
fn a_list_without_the_menu_button_still_draws_it_first() {
    let folder = crate::testing::settings::Folder::new("toolbar-no-menu-button");
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    show_toolbar(&mut harness, &folder, &["import", "undo"]);
    let bar = toolbar(&harness);
    let button = harness.get_by_role_and_label(Role::Button, "Menu").rect();
    assert_eq!(button.left(), bar.left() + 8.0);
    let import = on_toolbar(&harness, "Import…").expect("drawn");
    assert!(button.right() < import.rect().left());
    harness.key_press(Key::F10);
    harness.run();
    assert!(menu_open(&harness, "Menu"));
    assert_eq!(Toolbar::menu_anchor(&harness.ctx), Some(button));
    harness.key_press(Key::F10);
    harness.run();
    assert!(!menu_open(&harness, "Menu"));
    alt(&mut harness, Key::F, Some("f"));
    assert!(menu_open(&harness, "Menu"));
    assert!(menu_open(&harness, "File"));
}

/// An old file's `menu-button` in the middle of its list is skipped where it stands
/// (decision 92): the menu button is drawn once, first, on Linux, and nothing where the
/// id stands; on the Mac none. The id stays in the list.
#[test]
fn an_old_file_s_menu_button_draws_nothing_where_it_stands() {
    let list = ["import", "menu-button", "undo"];
    let folder = crate::testing::settings::Folder::new("toolbar-old-menu-button");
    for os in [OperatingSystem::Nix, OperatingSystem::Mac] {
        let mut harness = bench(os);
        harness.run();
        show_toolbar(&mut harness, &folder, &list);
        assert_eq!(
            harness.state().shell.workspace.shown.toolbar(),
            list,
            "{os:?}"
        );
        let bar = toolbar(&harness);
        let mut drawn: Vec<(f32, String)> = (harness.get_all_by_role(Role::Button))
            .filter(|b| bar.contains(b.rect().center()))
            .filter_map(|b| Some((b.rect().left(), b.accesskit_node().label()?.to_string())))
            .collect();
        drawn.sort_by(|a, b| a.0.total_cmp(&b.0));
        let names: Vec<&str> = drawn.iter().map(|(_, name)| name.as_str()).collect();
        let expected: &[&str] = if os == OperatingSystem::Mac {
            &["Import…", "Undo"]
        } else {
            &["Menu", "Import…", "Undo"]
        };
        assert_eq!(names, expected, "{os:?}");
        // Import… and Undo side by side, nothing between them.
        let import = on_toolbar(&harness, "Import…").expect("drawn").rect();
        let undo = harness.get_by_label("Undo").rect();
        assert!(
            undo.left() - import.right() < 8.0,
            "{os:?}: {import:?}, {undo:?}"
        );
    }
}
