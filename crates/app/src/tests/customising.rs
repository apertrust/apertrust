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

//! Customise Toolbar's mode and the Toolbar's own menu.

use super::*;
use crate::actions::Intent;
use crate::testing::actions::registry;

/// A right-click at `at` on the bench, its press and its release in one frame.
fn right_click_bench(harness: &mut Harness<'_, Bench>, at: egui::Pos2) {
    let right = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.run_steps(30);
    frame(
        harness,
        [egui::Event::PointerMoved(at), right(true), right(false)],
    );
    harness.run();
}

/// The bench with a person's own Complete workspace written into `folder`, Undo's place
/// right-clicked and Customise Toolbar… chosen: the mode on, Undo selected.
fn customising_bench(folder: &crate::testing::settings::Folder) -> Harness<'static, Bench> {
    customising_after(folder, |_| {})
}

/// [`customising_bench`], `before` run on the bench before Undo's place is right-clicked.
fn customising_after(
    folder: &crate::testing::settings::Folder,
    before: impl FnOnce(&mut Harness<'static, Bench>),
) -> Harness<'static, Bench> {
    let files = folder.0.join("workspaces");
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.caption_buttons = true;
    harness.state_mut().shell.workspace.files = workspaces::Files::new(files);
    harness.run();
    before(&mut harness);
    let undo = harness
        .get_by_role_and_label(Role::Button, "Undo")
        .rect()
        .center();
    right_click_bench(&mut harness, undo);
    harness
        .get_by_role_and_label(Role::MenuItem, "Customise Toolbar…")
        .click();
    harness.run();
    harness
}

/// The Toolbar list the workspace's own file holds as the writer left it, flushed, which
/// ends the writer; none where it holds none.
fn written(
    harness: &mut Harness<'_, Bench>,
    folder: &crate::testing::settings::Folder,
) -> Option<Vec<String>> {
    harness.state_mut().shell.workspace.files.flush();
    let files = folder.0.join("workspaces");
    let (read, _) = workspaces::Workspace::open(Some(&files), workspaces::COMPLETE);
    read.keeps_toolbar().then(|| read.toolbar().to_vec())
}

/// Decision 92: Customise Toolbar… from the toolbar menu on Undo enters the mode with
/// Undo selected: a modal dialog named with the workspace, holding the Toolbar as a list
/// box; the photo's Undo, Open… and View › Workspace rest. Esc leaves it, its Toolbar role
/// back, nothing written.
#[test]
fn customise_toolbar_enters_the_mode_on_the_item_it_opened_on() {
    let folder = crate::testing::settings::Folder::new("customise-enter");
    let mut harness = customising_bench(&folder);
    assert!(harness.state().shell.customising.draft.is_some());
    let dialog = harness.get_by_role(Role::Dialog);
    assert_eq!(
        dialog.accesskit_node().label().as_deref(),
        Some("Customise Toolbar — Complete")
    );
    let undo = harness.get_by_role_and_label(Role::ListBoxOption, "Undo");
    assert_eq!(undo.accesskit_node().is_selected(), Some(true));
    let state = harness.state().shell.state(&harness.ctx, true, true);
    for id in [ActionId::UNDO, ActionId::OPEN, ActionId::CUSTOMISE_TOOLBAR] {
        let action = registry().action(id).unwrap();
        assert!(!action.enabled(&state), "{} runs in the mode", id.0);
    }
    let workspace = actions::workspace(workspaces::COMPLETE);
    assert!(!registry().action(workspace).unwrap().enabled(&state));
    assert!(
        harness
            .state()
            .shell
            .workspace
            .announced
            .starts_with("Customise Toolbar, Complete.")
    );
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().shell.customising.draft.is_none());
    toolbar(&harness);
    assert!(harness.query_by_role(Role::ListBox).is_none());
    assert_eq!(written(&mut harness, &folder), None);
}

/// Decision 92: Alt+→ moves the selected item in the draft; Esc restores the list and
/// writes nothing; the same then Done writes `Move::Toolbar` once, the whole list.
#[test]
fn done_writes_the_draft_once_and_esc_writes_nothing() {
    let folder = crate::testing::settings::Folder::new("customise-done");
    let mut harness = customising_bench(&folder);
    let before = harness.state().shell.workspace.shown.toolbar().to_vec();
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowRight);
    harness.run();
    let draft = harness.state().shell.customising.draft.clone().unwrap();
    let at = before.iter().position(|id| id == "undo").unwrap();
    assert_eq!(draft.list()[at + 1], "undo");
    assert_eq!(harness.state().shell.workspace.shown.toolbar(), before);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().shell.workspace.shown.toolbar(), before);
    assert!(!harness.state().shell.workspace.shown.keeps_toolbar());
    // Again, then Done.
    let undo = harness
        .get_by_role_and_label(Role::Button, "Undo")
        .rect()
        .center();
    right_click_bench(&mut harness, undo);
    harness
        .get_by_role_and_label(Role::MenuItem, "Customise Toolbar…")
        .click();
    harness.run();
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowRight);
    harness.run();
    harness
        .get_by_role_and_label(Role::DefaultButton, "Done")
        .click();
    harness.run();
    assert!(harness.state().shell.customising.draft.is_none());
    let mut after = before.clone();
    after.swap(at, at + 1);
    assert_eq!(
        harness.state().shell.workspace.shown.toolbar(),
        after.as_slice()
    );
    assert_eq!(written(&mut harness, &folder), Some(after));
    assert_eq!(harness.state().shell.workspace.announced, "Toolbar saved");
}

/// Decision 92: Toolbar Labels in the mode flips the draft's labels, the Toolbar at once;
/// Esc puts them back and Done writes them; Reset then Done on a file with no list
/// writes nothing.
#[test]
fn the_labels_are_the_draft_s_until_done() {
    let folder = crate::testing::settings::Folder::new("customise-labels");
    let mut harness = customising_bench(&folder);
    assert!(harness.state().shell.toolbar_labels);
    let customise = |harness: &mut Harness<'_, Bench>, id: ActionId| {
        let state = harness.state().shell.state(&harness.ctx, false, false);
        let ctx = harness.ctx.clone();
        let shell = &mut harness.state_mut().shell;
        shell.run(id, &state, &ctx, &[]);
        harness.run();
    };
    customise(&mut harness, ActionId::TOOLBAR_LABELS);
    assert!(!harness.state().shell.labels_shown());
    assert!(harness.state().shell.toolbar_labels, "not written yet");
    let bar = harness.get_by_role(Role::ListBox).rect();
    assert_eq!(Toolbar::height(&theme(&harness.ctx), false), bar.height());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().shell.labels_shown());
    customise(&mut harness, ActionId::CUSTOMISE_TOOLBAR);
    customise(&mut harness, ActionId::TOOLBAR_LABELS);
    customise(&mut harness, ActionId::RESET_TOOLBAR);
    customise(&mut harness, ActionId::TOOLBAR_DONE);
    assert!(!harness.state().shell.toolbar_labels);
    assert_eq!(written(&mut harness, &folder), None);
}

/// Decision 94: in Touch mode the customise menu's Toolbar labels shows the labels on, as
/// the Toolbar draws them, though Toolbar labels is off.
#[test]
fn in_touch_mode_the_customise_menu_shows_the_labels_on() {
    let folder = crate::testing::settings::Folder::new("customise-touch-labels");
    let mut harness = customising_after(&folder, |harness| {
        press_action(harness, ActionId::TOOLBAR_LABELS);
        harness.run();
        press_action(harness, ActionId::TOUCH_MODE);
        harness.run();
    });
    assert!(!harness.state().shell.toolbar_labels);
    assert!(harness.state().shell.labels_shown());
    let undo = harness
        .get_by_role_and_label(Role::ListBoxOption, "Undo")
        .rect()
        .center();
    right_click_bench(&mut harness, undo);
    let (_, _, checked) = menu_line(&harness, Role::MenuItemCheckBox, "Toolbar Labels");
    assert_eq!(checked, Some(Toggled::True));
}

/// The Tools panel's edge, which resizes the panel as it is dragged.
fn panel_edge(harness: &Harness<'_, Bench>) -> egui::Rect {
    harness
        .get_by_role_and_label(Role::Splitter, "Tools panel width")
        .rect()
}

/// A drag of the Tools panel's edge 80 points towards the Viewer, as the pointer makes it,
/// frame by frame; the panel's edge before it.
fn drag_panel_edge(harness: &mut Harness<'static, Bench>) -> egui::Rect {
    let before = panel_edge(harness);
    let from = before.center();
    let to = from - egui::vec2(80.0, 0.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        harness,
        [egui::Event::PointerMoved(from), button(from, true)],
    );
    frame(harness, [egui::Event::PointerMoved(to)]);
    frame(harness, [button(to, false)]);
    harness.run();
    before
}

/// Decision 92: the window under the scrim takes no input in the mode: a drag of the Tools
/// panel's edge, which resizes the panel at once with no registry guard in its path,
/// leaves its width as it was, and the mode stays on. Without the scrim the drag moves it.
#[test]
fn the_dimmed_window_takes_no_input() {
    let folder = crate::testing::settings::Folder::new("customise-scrim");
    let mut harness = customising_bench(&folder);
    let before = drag_panel_edge(&mut harness);
    assert_eq!(panel_edge(&harness), before);
    assert!(harness.state().shell.customising.draft.is_some());

    // The same drag outside the mode moves the edge, so the unchanged edge above is the
    // scrim's doing.
    let mut plain = bench(OperatingSystem::Nix);
    plain.run();
    let before = drag_panel_edge(&mut plain);
    assert_ne!(panel_edge(&plain), before);
}

/// Decision 92: Add ▸ adds after the item its menu opened on and selects it; Remove from
/// Toolbar takes the selected item out, the next selected; Quit cancels the mode and
/// writes nothing.
#[test]
fn add_and_remove_change_the_draft_and_quit_cancels() {
    let folder = crate::testing::settings::Folder::new("customise-add");
    let mut harness = customising_bench(&folder);
    let undo = harness
        .get_by_role_and_label(Role::ListBoxOption, "Undo")
        .rect()
        .center();
    right_click_bench(&mut harness, undo);
    harness.get_by_label("Add").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Open…")
        .click();
    harness.run();
    let ctx = harness.ctx.clone();
    let draft = harness.state().shell.customising.draft.clone().unwrap();
    let at = draft.list().iter().position(|id| *id == "undo").unwrap();
    assert_eq!(draft.list()[at + 1], "open");
    assert_eq!(draft.selected(), Some(at + 1));
    assert!(
        harness
            .state()
            .shell
            .workspace
            .announced
            .starts_with("Open"),
        "{}",
        harness.state().shell.workspace.announced
    );
    harness.key_press(Key::Delete);
    harness.run();
    let draft = harness.state().shell.customising.draft.clone().unwrap();
    assert!(!draft.list().contains(&"open"));
    assert_eq!(draft.selected(), Some(at + 1));
    let shell = &mut harness.state_mut().shell;
    shell.apply(Intent::Quit, &ctx, &[]);
    assert!(harness.state().shell.customising.draft.is_none());
    assert_eq!(written(&mut harness, &folder), None);
}

/// The customise mode photographed, the window dimmed under the Toolbar, its customise
/// menu open on Undo with Add ▸ open: on Linux's frame, with the menu button and the
/// caption buttons, and on the Mac's, with room for the traffic lights; in the dark and
/// light themes; 1440 and 960 points wide; and at 200% in the dark theme.
#[test]
fn the_customise_mode_is_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    let frames = [
        ("linux", OperatingSystem::Nix),
        ("mac", OperatingSystem::Mac),
    ];
    let looks = [
        (Builtin::Dark, "dark", 1440.0, 1.0),
        (Builtin::Light, "light", 1440.0, 1.0),
        (Builtin::Dark, "dark", 960.0, 1.0),
        (Builtin::Light, "light", 960.0, 1.0),
        (Builtin::Dark, "dark", 1440.0, 2.0),
    ];
    for (frame, os) in frames {
        for (which, theme_name, width, scale) in looks {
            let folder = crate::testing::settings::Folder::new("customise-snapshot");
            let size = egui::vec2(width, 600.0);
            let settings = Settings::default();
            let settings = Settings {
                theme: which,
                ..settings
            };
            let mut harness = bench_in(os, &settings, size, scale);
            let bench = harness.state_mut();
            // The Mac's frame with room for the traffic lights where the window cannot be
            // reached, as on every machine a test draws; Linux's on whatever machine draws
            // it, libadwaita's buttons too.
            if os != OperatingSystem::Mac {
                bench.shell.caption_buttons = true;
                bench.shell.caption_style = CaptionStyle::Linux;
            }
            bench.shell.workspace.files = workspaces::Files::new(folder.0.join("workspaces"));
            harness.run();
            let ctx = harness.ctx.clone();
            let state = harness.state().shell.state(&ctx, false, false);
            let shell = &mut harness.state_mut().shell;
            shell.run(ActionId::CUSTOMISE_TOOLBAR, &state, &ctx, &[]);
            harness.run_steps(30);
            let undo = harness
                .get_by_role_and_label(Role::ListBoxOption, "Undo")
                .rect()
                .center();
            right_click_bench(&mut harness, undo);
            harness.get_by_label("Add").click();
            harness.run();
            let at = if scale > 1.0 { "-200" } else { "" };
            harness.snapshot(format!(
                "customise-toolbar-{frame}-{theme_name}-{width}{at}"
            ));
            results.extend_harness(&mut harness);
        }
    }
}

/// The Toolbar's customise mode on a bench 960 points wide, in the frame of `os`.
fn customising_at_960(os: OperatingSystem) -> Harness<'static, Bench> {
    let folder = crate::testing::settings::Folder::new("customise-last");
    let mut harness = bench_in(os, &Settings::default(), egui::vec2(960.0, 600.0), 1.0);
    let bench = harness.state_mut();
    if os != OperatingSystem::Mac {
        bench.shell.caption_buttons = true;
        bench.shell.caption_style = CaptionStyle::Linux;
    }
    bench.shell.workspace.files = workspaces::Files::new(folder.0.join("workspaces"));
    harness.run();
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    harness
        .state_mut()
        .shell
        .run(ActionId::CUSTOMISE_TOOLBAR, &state, &ctx, &[]);
    harness.run_steps(60);
    harness
}

/// The last entry's plate, as the line left it of it, and where the line ends: a gap
/// before » (a Toolbar button wide), which stands a gap before Done.
fn last_entry_and_line_end(harness: &Harness<'_, Bench>) -> (egui::Rect, f32) {
    let t = apertrust_ui::theme(&harness.ctx);
    let done = harness
        .get_by_role_and_label(Role::DefaultButton, "Done")
        .rect();
    let end = done.left() - t.spacing.m - t.sizes.toolbar_button - t.spacing.xxs;
    let last = harness.query_all_by_role(Role::ListBoxOption).last();
    (last.expect("the list's last entry").rect(), end)
}

/// Decision 92: at 960 points, customising, the Toolbar never folds, so its last entry can
/// be scrolled whole into view, by the wheel to the end and by End or → selecting it: its
/// plate then ends the 2 points of its inset short of the line's end, left of » and Done,
/// the end's fade gone, and the line has not scrolled past it. Home brings the start back,
/// the last entry out of view again. (#1285)
#[test]
fn the_customising_toolbar_scrolls_to_its_last_entry_at_960_points() {
    const INSET: f32 = 2.0;
    let wheel = |delta: f32| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(-delta, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    // The plate whole and nothing laid over its end: the pixel just inside the line's end
    // is the plate's own fill, as one at the plate's start.
    let whole = |harness: &mut Harness<'_, Bench>| {
        let (last, end) = last_entry_and_line_end(harness);
        assert!(
            (end - INSET - last.right()).abs() < 0.01,
            "the last plate ends at {}, the line at {end}",
            last.right()
        );
        let ppp = harness.ctx.pixels_per_point();
        let image = harness.render().expect("drawn");
        let at = |x: f32| *image.get_pixel((x * ppp) as u32, ((last.top() + 4.0) * ppp) as u32);
        assert_eq!(at(last.right() - 8.0), at(last.left() + 8.0), "faded");
    };
    for os in [OperatingSystem::Mac, OperatingSystem::Nix] {
        let mut harness = customising_at_960(os);
        let (last, end) = last_entry_and_line_end(&harness);
        assert!(
            last.right() > end,
            "{os:?}: the last plate is out of view at the start"
        );

        // The wheel, further than the line goes.
        let over = toolbar(&harness).center();
        frame(&mut harness, [egui::Event::PointerMoved(over)]);
        for _ in 0..6 {
            frame(&mut harness, [wheel(2000.0)]);
            harness.run_steps(30);
        }
        whole(&mut harness);
        let wheeled = last_entry_and_line_end(&harness).0;
        // One more flick moves nothing: the scroll ends with the plate.
        frame(&mut harness, [wheel(500.0)]);
        harness.run_steps(30);
        assert_eq!(last_entry_and_line_end(&harness).0, wheeled);

        // Home, then End: the selection brings the plate in view.
        harness.key_press(Key::Home);
        harness.run_steps(30);
        assert!(
            last_entry_and_line_end(&harness).0.right() > end,
            "{os:?}: Home"
        );
        harness.key_press(Key::End);
        harness.run_steps(30);
        whole(&mut harness);
        assert_eq!(last_entry_and_line_end(&harness).0, wheeled);

        // Home, then → one entry at a time to the last.
        harness.key_press(Key::Home);
        harness.run_steps(30);
        let entries = harness.query_all_by_role(Role::ListBoxOption).count();
        for _ in 1..entries {
            harness.key_press(Key::ArrowRight);
            harness.run_steps(30);
        }
        whole(&mut harness);
        assert_eq!(last_entry_and_line_end(&harness).0, wheeled);
        let selected = harness.query_all_by_role(Role::ListBoxOption).last();
        assert_eq!(selected.unwrap().accesskit_node().is_selected(), Some(true));
    }
}

/// Decision 92: the Tools panel's keys rest while customising, the panel dimmed: Ctrl+1
/// and L choose no tab, Ctrl+Shift+F opens no search, and the tab kept is unchanged;
/// at rest Ctrl+1 still chooses Photos.
#[test]
fn the_tools_panel_s_keys_rest_while_customising() {
    let folder = crate::testing::settings::Folder::new("customise-panel-keys");
    let mut harness = customising_bench(&folder);
    let tab = harness.state().shell.workspace.panel_tab;
    assert_ne!(tab, PHOTOS, "Photos chosen already");
    for (modifiers, key) in [
        (Modifiers::COMMAND, Key::Num1),
        (Modifiers::NONE, Key::L),
        (Modifiers::COMMAND | Modifiers::SHIFT, Key::F),
    ] {
        harness.key_press_modifiers(modifiers, key);
        harness.run();
        assert_eq!(
            harness.state().shell.workspace.panel_tab,
            tab,
            "{modifiers:?} {key:?}"
        );
        assert!(
            harness.state().shell.workspace.find.is_none(),
            "{modifiers:?} {key:?}"
        );
        assert!(harness.state().shell.customising.draft.is_some());
    }
    harness.key_press(Key::Escape);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num1);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, PHOTOS);
}

/// Decision 92: the toolbar menu at rest holds Toolbar Labels, Customise Toolbar…,
/// enabled, and Help (decision 97), and no Hide or Reset Toolbar, on an item and on the
/// menu button alike:
/// arranging and its reset are the customise mode's alone.
#[test]
fn the_toolbar_menu_at_rest_holds_no_hide() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.caption_buttons = true;
    harness.run();
    let labels = |harness: &Harness<'_, Bench>| -> Vec<String> {
        let items = (harness.query_all_by_role(Role::MenuItem))
            .chain(harness.query_all_by_role(Role::MenuItemCheckBox));
        let mut labels: Vec<String> = (items.filter_map(|item| item.accesskit_node().label()))
            .map(|label| label.to_string())
            .collect();
        labels.sort();
        labels
    };
    let undo = harness
        .get_by_role_and_label(Role::Button, "Undo")
        .rect()
        .center();
    right_click_bench(&mut harness, undo);
    let on_undo = labels(&harness);
    assert_eq!(on_undo, ["Customise Toolbar…", "Help", "Toolbar Labels"]);
    assert!(
        on_undo.iter().all(|l| !l.starts_with("Hide")),
        "{on_undo:?}"
    );
    let customise = harness.get_by_role_and_label(Role::MenuItem, "Customise Toolbar…");
    assert!(!customise.accesskit_node().is_disabled());
    harness.key_press(Key::Escape);
    harness.run();
    // Shift+F10 on the menu button: the same three.
    harness.get_by_role_and_label(Role::Button, "Menu").focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, egui::Key::F10);
    harness.run();
    let on_menu = labels(&harness);
    assert!(
        on_menu.iter().all(|l| !l.starts_with("Hide")),
        "{on_menu:?}"
    );
    assert_eq!(on_menu, ["Customise Toolbar…", "Help", "Toolbar Labels"]);
}

/// Decision 92: the customise menu's Reset Toolbar is drawn disabled while the draft is
/// the default and the workspace's file holds no `toolbar` list; once the mode has
/// written one it is enabled, and Reset then Done shows the default Toolbar again, the
/// removed item back, and takes the list out of the file, its tabs kept.
#[test]
fn reset_toolbar_brings_the_default_toolbar_back() {
    let folder = crate::testing::settings::Folder::new("toolbar-menu-reset");
    let files = folder.0.join("workspaces");
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.caption_buttons = true;
    harness.state_mut().shell.workspace.files = workspaces::Files::new(files.clone());
    harness.run();
    let before = harness.state().shell.workspace.shown.toolbar().to_vec();
    // The customise menu, from the keys on the line, nothing selected.
    let customise = |harness: &mut Harness<'_, Bench>| {
        let ctx = harness.ctx.clone();
        let state = harness.state().shell.state(&ctx, false, false);
        let shell = &mut harness.state_mut().shell;
        shell.run(ActionId::CUSTOMISE_TOOLBAR, &state, &ctx, &[]);
        harness.run();
    };
    let reset_disabled = |harness: &mut Harness<'_, Bench>| {
        harness.key_press_modifiers(Modifiers::SHIFT, egui::Key::F10);
        harness.run();
        let reset = harness.get_by_role_and_label(Role::MenuItem, "Reset Toolbar");
        reset.accesskit_node().is_disabled()
    };
    customise(&mut harness);
    assert!(reset_disabled(&mut harness));
    harness.key_press(Key::Escape);
    harness.run();
    // Undo removed, and Done.
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().shell.customising.draft.is_none());
    customise(&mut harness);
    let undo = harness
        .get_by_role_and_label(Role::ListBoxOption, "Undo")
        .rect()
        .center();
    right_click_bench(&mut harness, undo);
    harness
        .get_by_role_and_label(Role::MenuItem, "Remove from Toolbar")
        .click();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.state().shell.customising.draft.is_none());
    assert!(harness.query_by_label("Undo").is_none());
    // Reset in the mode, then Done.
    customise(&mut harness);
    assert!(!reset_disabled(&mut harness));
    harness
        .get_by_role_and_label(Role::MenuItem, "Reset Toolbar")
        .click();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.state().shell.customising.draft.is_none());
    assert_eq!(harness.state().shell.workspace.shown.toolbar(), before);
    harness.get_by_role_and_label(Role::Button, "Undo");
    harness.state_mut().shell.workspace.files.flush();
    let text = std::fs::read_to_string(files.join("complete.toml")).expect("written");
    let table: toml::Table = text.parse().expect("TOML");
    assert!(table.get("toolbar").is_none(), "{text}");
    assert!(table.get("tabs").is_some(), "{text}");
    let (read, _) = workspaces::Workspace::open(Some(&files), workspaces::COMPLETE);
    assert_eq!(read.toolbar(), before);
}

/// Decision 92: Guides is on the Toolbar, after the cursors' well, a toggle pressed
/// while the guides are on: its click and G turn them on and off, and with no photo it is
/// drawn disabled. The viewer bar has none.
#[test]
fn guides_on_the_toolbar_is_a_toggle_pressed_while_on() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    let guides = |harness: &Harness<'_, Bench>| {
        let node = harness.get_by_role_and_label(Role::Button, "Guides");
        let node = node.accesskit_node();
        (node.is_disabled(), node.toggled())
    };
    assert_eq!(guides(&harness), (false, Some(Toggled::False)));
    let well = well(&harness);
    let button = harness.get_by_role_and_label(Role::Button, "Guides").rect();
    assert!(button.left() > well.right(), "{button:?}, {well:?}");
    harness
        .get_by_role_and_label(Role::Button, "Guides")
        .click();
    harness.run();
    assert!(harness.state().shell.guides);
    harness.run();
    assert_eq!(guides(&harness), (false, Some(Toggled::True)));
    harness.key_press(Key::G);
    harness.run();
    assert!(!harness.state().shell.guides);
    assert_eq!(
        harness
            .query_all_by_role_and_label(Role::Button, "Guides")
            .count(),
        1
    );
    // With no photo, disabled.
    harness.state_mut().no_photo();
    harness.run();
    assert_eq!(guides(&harness), (true, Some(Toggled::False)));
}

/// Decision 92: a right-click on Guides, or Shift+F10 on it focused, opens the toolbar menu
/// alone, named Toolbar, as on any item, none of Guides' types in it; its tooltip is its words
/// and key, with no line naming a menu.
#[test]
fn a_right_click_and_shift_f10_on_guides_open_the_toolbar_menu_alone() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.caption_buttons = true;
    harness.run();
    let guides = harness.get_by_role_and_label(Role::Button, "Guides");
    guides.hover();
    harness.run();
    assert!(harness.query_by_label("Guides (G)").is_some());
    assert!(harness.query_by_label_contains("Right-click").is_none());
    let alone = |harness: &Harness<'_, Bench>| {
        assert!(
            harness
                .query_by_role_and_label(Role::Menu, "Toolbar")
                .is_some()
        );
        assert!(harness.query_by_label("Customise Toolbar…").is_some());
        let types = harness.query_all_by_role(Role::MenuItemCheckBox);
        let guides = types.filter(|node| node.accesskit_node().label().as_deref() == Some("Grid"));
        assert_eq!(guides.count(), 0, "a guide type in the toolbar menu");
    };
    let at = harness
        .get_by_role_and_label(Role::Button, "Guides")
        .rect()
        .center();
    right_click_bench(&mut harness, at);
    alone(&harness);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_role(Role::Menu).is_none());
    harness
        .get_by_role_and_label(Role::Button, "Guides")
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, egui::Key::F10);
    harness.run();
    alone(&harness);
    assert!(!harness.state().shell.guides, "opening a menu runs nothing");
}

/// Decision 92: a right-click on the Toolbar's empty area opens the toolbar menu, never
/// the window's, which stays on the system's own key; its Toolbar Labels turns the
/// labels off, and on again, at once, the Toolbar 44 points tall without them and 62
/// with, and Customise Toolbar… is enabled.
#[test]
fn a_right_click_on_the_toolbar_opens_the_toolbar_menu_and_never_the_window_s() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.caption_buttons = true;
    harness.run();
    assert!(harness.state().shell.toolbar_labels);
    for on in [false, true] {
        let empty = empty_point(&harness);
        let right = |pressed| egui::Event::PointerButton {
            pos: empty,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        harness.run_steps(30);
        frame(
            &mut harness,
            [egui::Event::PointerMoved(empty), right(true), right(false)],
        );
        harness.run();
        assert!(harness.state().stand.window().menus.is_empty());
        let customise = harness.get_by_label("Customise Toolbar…");
        assert!(!customise.accesskit_node().is_disabled());
        harness
            .get_by_role_and_label(Role::MenuItemCheckBox, "Toolbar Labels")
            .click();
        harness.run();
        assert_eq!(harness.state().shell.toolbar_labels, on);
        let bar = toolbar(&harness);
        assert_eq!(bar.height(), if on { 62.0 } else { 44.0 });
        assert_eq!(Toolbar::height(&theme(&harness.ctx), on), bar.height());
    }
}

/// Decision 92: a right-click on the menu button opens the window's menu where it was
/// let go, in physical pixels, as a title bar's icon does, never the toolbar menu.
#[test]
fn a_right_click_on_the_menu_button_opens_the_window_s_menu() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.caption_buttons = true;
    harness.run();
    let menu = harness
        .get_by_role_and_label(Role::Button, "Menu")
        .rect()
        .center();
    let right = |pressed| egui::Event::PointerButton {
        pos: menu,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.run_steps(30);
    frame(
        &mut harness,
        [egui::Event::PointerMoved(menu), right(true), right(false)],
    );
    harness.run();
    let ppp = harness.ctx.pixels_per_point();
    assert_eq!(harness.state().stand.window().menus, vec![menu * ppp]);
    assert!(harness.query_by_label("Customise Toolbar…").is_none());
}

/// The toolbar menu is an open list to Esc while a picker is on (decision 104): the
/// first Esc closes the menu and leaves the picker on, the next ends it.
#[test]
fn esc_closes_the_toolbar_menu_before_it_ends_a_picker() {
    let chosen = |harness: &Harness<'_, Bench>| harness.state().shell.cursors.mode.chosen();
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.caption_buttons = true;
    harness.run();
    spot_on(&mut harness);
    offs(&mut harness);
    let empty = empty_point(&harness);
    let right = |pressed| egui::Event::PointerButton {
        pos: empty,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.run_steps(30);
    frame(
        &mut harness,
        [egui::Event::PointerMoved(empty), right(true), right(false)],
    );
    harness.run();
    assert!(harness.query_by_label("Customise Toolbar…").is_some());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Customise Toolbar…").is_none());
    assert_eq!(offs(&mut harness), 0);
    assert_eq!(chosen(&harness), SPOT);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(offs(&mut harness), 1);
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
}

/// What a screen reader's request could have changed: the commands sent, the Tools panel's
/// tab, the focus, and whether a menu is open.
#[derive(Debug, PartialEq)]
struct Reached {
    sent: String,
    tab: usize,
    focus: Option<egui::Id>,
    menu: bool,
}

fn reached(harness: &Harness<'_, Bench>) -> Reached {
    Reached {
        sent: format!("{:?}", harness.state().commands()),
        tab: harness.state().shell.workspace.panel_tab,
        focus: harness.ctx.memory(|memory| memory.focused()),
        menu: harness.query_by_role(Role::Menu).is_some(),
    }
}

/// The bench with a live photo, Exposure open and a folder of two photos in the Browser,
/// the customise mode on or off.
fn photos_bench(
    folder: &crate::testing::settings::Folder,
    customising: bool,
) -> Harness<'static, Bench> {
    let open = |harness: &mut Harness<'static, Bench>| {
        harness
            .state_mut()
            .open_folder_at("/photos", &["a.ARW", "b.ARW"]);
        harness.run();
        harness.state().open_sized(EXTENT);
        harness.state().frame_shown(EXTENT);
        harness.state_mut().shell.set_section_open("exposure", true);
        harness.run();
        harness.run();
    };
    let mut harness = if customising {
        customising_after(folder, open)
    } else {
        let mut harness = bench(OperatingSystem::Nix);
        open(&mut harness);
        harness
    };
    harness.state_mut().forget_sent();
    harness
}

/// What a screen reader asks of the node with the `role` and `label` in a frame: `action`
/// with its `data`, through the app's `raw_input_hook` as eframe's frame is.
fn ask(
    harness: &mut Harness<'_, Bench>,
    (role, label): (Role, &str),
    action: Action,
    data: Option<ActionData>,
) {
    let (target_node, target_tree) = harness
        .get_by_role_and_label(role, label)
        .accesskit_node()
        .locate();
    let request = ActionRequest {
        action,
        target_tree,
        target_node,
        data,
    };
    hooked_frame(harness, [egui::Event::AccessKitActionRequest(request)]);
    harness.run();
}

/// Decision 92: while customising, a screen reader's request to a node outside the Toolbar
/// and its popups is dropped before any widget reads it, focus ones too: Exposure's
/// slider set, stepped or focused, a thumbnail's menu asked for. Each changes something at
/// rest, so the table sees the drop and not a request that never worked. The tab's click
/// guards another rule, not this filter: the app already ignores a tab chosen under the
/// scrim.
#[test]
fn the_dimmed_window_takes_no_request_of_a_screen_reader() {
    let slider = (Role::Slider, "Exposure");
    let cases = [
        (
            "set",
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(1.5)),
        ),
        ("increment", slider, Action::Increment, None),
        ("focus", slider, Action::Focus, None),
        // Held by the app's own rule, with or without the filter.
        ("tab (own rule)", (Role::Tab, "Photos"), Action::Click, None),
        (
            "thumbnail menu",
            (Role::ListItem, "b.ARW"),
            Action::ShowContextMenu,
            None,
        ),
    ];
    for (name, target, action, data) in cases {
        let folder = crate::testing::settings::Folder::new("customise-requests");
        let mut rest = photos_bench(&folder, false);
        let before = reached(&rest);
        ask(&mut rest, target, action, data.clone());
        assert_ne!(reached(&rest), before, "{name} at rest changes something");
        let mut harness = photos_bench(&folder, true);
        let before = reached(&harness);
        ask(&mut harness, target, action, data);
        assert_eq!(reached(&harness), before, "{name} while customising");
        assert!(harness.state().shell.customising.draft.is_some());
    }
}

/// Decision 92: once the mode ends, by Done or by Esc, the window below takes a screen
/// reader's requests again: Exposure's slider set is sent.
#[test]
fn the_window_takes_requests_again_after_done_and_esc() {
    for name in ["done", "esc"] {
        let folder = crate::testing::settings::Folder::new("customise-leaves");
        let mut harness = photos_bench(&folder, true);
        if name == "done" {
            let done = harness.get_by_role_and_label(Role::DefaultButton, "Done");
            done.click();
        } else {
            harness.key_press(Key::Escape);
        }
        harness.run();
        assert!(harness.state().shell.customising.draft.is_none(), "{name}");
        let before = reached(&harness);
        ask(
            &mut harness,
            (Role::Slider, "Exposure"),
            Action::SetValue,
            Some(ActionData::NumericValue(1.5)),
        );
        assert_ne!(reached(&harness), before, "{name} lets requests through");
    }
}

/// Decision 92: a screen reader's request to a Toolbar option still reaches it: moving
/// the selected item with its custom action.
#[test]
fn a_toolbar_option_still_takes_a_request_of_a_screen_reader() {
    let folder = crate::testing::settings::Folder::new("customise-option");
    let mut harness = customising_bench(&folder);
    let before = harness.state().shell.customising.draft.clone().unwrap();
    let at = before.list().iter().position(|id| *id == "undo").unwrap();
    // The option's custom action that moves it right.
    let move_right = 1;
    ask(
        &mut harness,
        (Role::ListBoxOption, "Undo"),
        Action::CustomAction,
        Some(ActionData::CustomAction(move_right)),
    );
    let after = harness.state().shell.customising.draft.clone().unwrap();
    assert_eq!(after.list()[at + 1], "undo");
}

/// The bench of a photo open whose edit could not be written, on Linux, whose host draws
/// its alerts, the customise mode on and `part` taken out of the Toolbar's list.
fn guarded_bench(part: &str, host: &FakeHost) -> Harness<'static, Bench> {
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let size = egui::vec2(1200.0, 600.0);
    let mut harness = bench_on(
        OperatingSystem::Nix,
        &Settings::default(),
        size,
        1.0,
        host.clone(),
        restart,
    );
    let folder = crate::testing::settings::Folder::new("customise-guard");
    harness.state_mut().shell.workspace.files = workspaces::Files::new(folder.0.join("workspaces"));
    harness
        .state_mut()
        .open_photo_at(crate::testing::export_again::PHOTO);
    harness.run();
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, true, false);
    harness
        .state_mut()
        .shell
        .run(ActionId::CUSTOMISE_TOOLBAR, &state, &ctx, &[]);
    harness.run_steps(30);
    let shell = &mut harness.state_mut().shell;
    let list = shell.customising.draft.as_ref().expect("the mode is on");
    let at = list
        .list()
        .iter()
        .position(|id| *id == part)
        .expect("listed");
    shell.remove_item(at, &ctx);
    harness.run();
    harness
}

/// Decision 92: a part the list leaves out still guards a failed write, drawn while
/// customising, and a press on its warning does what it does at rest: asks why the edit is
/// not saved, the mode staying on under the alert.
#[test]
fn the_not_saved_guard_asks_why_while_customising() {
    let host = with_drawn_alerts();
    let mut harness = guarded_bench("save-state", &host);
    let through = harness.state_mut().change_edit();
    harness.state().save_failed(through, "disk full");
    harness.run();
    assert_eq!(asked_alerts(&host), 0);
    harness
        .get_by_role_and_label(Role::Button, "Not saved")
        .click();
    harness.run();
    assert_eq!(asked_alerts(&host), 1);
    assert_eq!(
        harness.state().alerts.pending(),
        Some(alerts::Purpose::Save)
    );
    assert!(host.0.borrow().alert.is_some());
    assert!(harness.state().shell.customising.draft.is_some());
}

/// Decision 92: a part the list leaves out still guards a failed job, drawn while
/// customising, and a press on its spinner opens the jobs window as it does at rest, the
/// mode staying on.
#[test]
fn the_jobs_guard_opens_the_jobs_window_while_customising() {
    use apertrust_engine::jobs::{Failure, State};
    let host = FakeHost::on(OperatingSystem::Nix);
    let mut harness = guarded_bench("jobs", &host);
    let job = crate::testing::jobs::ids(1)[0];
    let added = crate::testing::jobs::added(job, apertrust_engine::jobs::Queue::UserExport, None);
    harness.state().queue(added);
    let failure = Failure::new("engine", "the engine stopped");
    let ended = crate::testing::jobs::ended(job, State::Finished, Some(failure));
    harness.state().queue(ended);
    harness.run();
    assert!(host.0.borrow().jobs.is_none());
    harness.get_by_role_and_label(Role::Button, "Jobs").click();
    harness.run();
    assert!(host.0.borrow().jobs.is_some());
    assert!(harness.state().shell.customising.draft.is_some());
}
