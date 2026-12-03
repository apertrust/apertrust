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

//! Touch mode (decision 94): the Interface setting, View › Touch Mode, the mode the
//! components ask, the names always shown, and Import inside the main window in Touch mode
//! (decision 114), About centred below the Toolbar.

use apertrust_ui::Mode;
use apertrust_ui::components::ImportWindow;

use super::*;
use crate::settings::registry::{INTERFACE_MODE, TOOLBAR_LABELS, TOOLS_PANEL_TAB_NAMES};
use crate::testing::actions::registry;

/// The mode as the frame left it: the shell's, the one the components ask, the one the
/// settings keep, and whether View › Touch Mode shows checked.
fn modes(harness: &Harness<'_, Bench>) -> (Mode, Mode, Option<toml::Value>, Option<bool>) {
    let bench = harness.state();
    let state = bench.state(&harness.ctx);
    let action = registry().action(ActionId::TOUCH_MODE).expect("declared");
    (
        bench.shell.to_settings(&harness.ctx).mode,
        apertrust_ui::mode(&harness.ctx),
        bench.keeper.value(&INTERFACE_MODE),
        action.checked(&state),
    )
}

/// View › Touch Mode switches `interface.mode` to Touch, checked, and back to Standard,
/// the components asking the mode it set and the settings keeping it; Settings' row sets
/// it too.
#[test]
fn view_touch_mode_switches_the_setting_and_shows_it_checked() {
    let mut harness = bench(OperatingSystem::Nix);
    let standard = (
        Mode::Standard,
        Mode::Standard,
        Some("standard".into()),
        Some(false),
    );
    let touch = (Mode::Touch, Mode::Touch, Some("touch".into()), Some(true));
    assert_eq!(modes(&harness), standard);
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    assert_eq!(modes(&harness), touch);
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    assert_eq!(modes(&harness), standard);
    let ctx = harness.ctx.clone();
    let app = &mut harness.state_mut().app;
    set_in_settings(
        &mut app.shell,
        &mut app.keeper,
        INTERFACE_MODE.id,
        "touch",
        &ctx,
    );
    harness.run();
    assert_eq!(modes(&harness), touch);
}

/// The bench starts in the mode its settings give, the components asking it before the
/// first frame draws anything.
#[test]
fn the_app_starts_in_the_mode_settings_give() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let harness = bench_with(OperatingSystem::Nix, &settings);
    assert_eq!(apertrust_ui::mode(&harness.ctx), Mode::Touch);
    assert_eq!(harness.state().shell.mode, Mode::Touch);
}

/// Decision 114: in Touch mode Import opens inside the main window whatever Open Import
/// says, and in its own window again once View › Touch Mode turns it off.
#[test]
fn in_touch_mode_import_opens_inside_the_main_window() {
    for touch in [true, false] {
        let mut harness = bench(OperatingSystem::Nix);
        if touch {
            press_action(&mut harness, ActionId::TOUCH_MODE);
        }
        assert_eq!(harness.state().shell.import.opens, ImportWindow::Separate);
        press_action(&mut harness, ActionId::IMPORT);
        harness.run();
        assert_eq!(harness.state().shell.inside.is_some(), touch, "{touch}");
        let hosted = harness.state().host.0.borrow();
        let window = hosted.dialog.as_ref().map(|dialog| dialog.id());
        assert_eq!(window, (!touch).then_some("import"), "{touch}");
    }
}

/// Decision 94: once View › Touch Mode turns Touch mode on, Settings › Import's Open
/// Import is drawn disabled, its tooltip saying why; in Standard it can be changed.
#[test]
fn in_touch_mode_settings_draws_open_import_disabled_saying_why() {
    let why = "Touch mode always opens Import inside the main window.";
    for touch in [false, true] {
        let host = FakeHost::on(OperatingSystem::Mac);
        let mut harness = dialogged(host.clone());
        if touch {
            press_action(&mut harness, ActionId::TOUCH_MODE);
        }
        press_action(&mut harness, ActionId::SETTINGS);
        let mut window = host.draw(OperatingSystem::Mac);
        window.get_by_role_and_label(Role::Tab, "Import").click();
        window.run();
        let combo = window.get_by_role_and_label(Role::ComboBox, "Open Import");
        assert_eq!(combo.accesskit_node().is_disabled(), touch, "{touch}");
        let label = window.get_by_role_and_label(Role::Label, "Open Import");
        let said = label.accesskit_node().description();
        assert_eq!(said.as_deref() == Some(why), touch, "{said:?}");
    }
}

/// What the frame shows of the names: the Toolbar's height and a labelled button's, a
/// tab's height, and what `toolbar.labels` and `tools_panel.tab_names` keep.
fn names(harness: &Harness<'_, Bench>) -> (f32, f32, f32, [Option<toml::Value>; 2]) {
    let import = harness
        .get_by_role_and_label(Role::Button, "Import…")
        .rect();
    let tab = harness.get_by_role_and_label(Role::Tab, "Photos").rect();
    let keeper = &harness.state().keeper;
    let kept = [
        keeper.value(&TOOLBAR_LABELS),
        keeper.value(&TOOLS_PANEL_TAB_NAMES),
    ];
    (
        toolbar(harness).height(),
        import.height(),
        tab.height(),
        kept,
    )
}

/// Decision 94: in Touch mode the Toolbar's labels and the tabs' names show with
/// `toolbar.labels` and `tools_panel.tab_names` off, the Toolbar 64 points high, its
/// labelled buttons 56; the settings keep what they say, and Standard hides the names
/// again.
#[test]
fn touch_mode_shows_the_names_with_their_settings_off() {
    let settings = Settings {
        toolbar_labels: false,
        tab_names: false,
        ..Settings::default()
    };
    let mut harness = bench_with(OperatingSystem::Nix, &settings);
    harness.run();
    let off = [Some(false.into()), Some(false.into())];
    assert_eq!(names(&harness), (44.0, 32.0, 32.0, off.clone()));
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    assert_eq!(names(&harness), (64.0, 56.0, 52.0, off.clone()));
    let kept = harness.state().shell.to_settings(&harness.ctx);
    assert!(!kept.toolbar_labels && !kept.tab_names);
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    assert_eq!(names(&harness), (44.0, 32.0, 32.0, off));
}

/// Decision 94: in Touch mode Settings draws Toolbar labels and Show tab names disabled,
/// their tooltips saying Touch mode always shows the names; in Standard they can be changed.
#[test]
fn in_touch_mode_settings_draws_the_names_rows_disabled_saying_why() {
    let rows = [
        (
            "General",
            "Toolbar labels",
            "Touch mode always shows the Toolbar's labels.",
        ),
        (
            "Editing",
            "Show tab names",
            "Touch mode always shows the tabs' names.",
        ),
    ];
    for touch in [false, true] {
        let host = FakeHost::on(OperatingSystem::Mac);
        let mut harness = dialogged(host.clone());
        if touch {
            press_action(&mut harness, ActionId::TOUCH_MODE);
        }
        press_action(&mut harness, ActionId::SETTINGS);
        let mut window = host.draw(OperatingSystem::Mac);
        for (page, row, why) in rows {
            window.get_by_role_and_label(Role::Tab, page).click();
            window.run();
            let switch = window.get_by_role_and_label(Role::Switch, row);
            assert_eq!(switch.accesskit_node().is_disabled(), touch, "{row}");
            let label = window.get_by_role_and_label(Role::Label, row);
            let said = label.accesskit_node().description();
            assert_eq!(said.as_deref() == Some(why), touch, "{said:?}");
        }
    }
}

/// Decision 94: in Touch mode a line of pickers leaves its 44-point buttons their room, so
/// Colour calibration's CAT tab, whose illuminant's swatch fills its line up to its picker,
/// is laid inside the Tools panel: nothing past the panel's end, and the Viewer ending
/// where the panel starts, never over it.
#[test]
fn in_touch_mode_a_line_of_pickers_stays_inside_the_tools_panel() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = bench_with(OperatingSystem::Nix, &settings);
    harness.state_mut().shell.reveal("channelmixerrgb");
    harness.run();
    let panel = harness
        .get_by_role_and_label(Role::TabList, "Tools panel tabs")
        .rect();
    let picker = harness
        .get_by_role_and_label(Role::Button, "Illuminant from an image area")
        .rect();
    let viewer = harness
        .get_by_role_and_label(Role::Toolbar, "Viewer bar")
        .rect();
    assert!(picker.right() <= panel.right(), "{picker:?} in {panel:?}");
    assert!(viewer.right() <= panel.left(), "{viewer:?} over {panel:?}");
}

/// Decision 94: in Touch mode Toolbar Labels rests, for its keys, and the toolbar menu's
/// item and View › Panels' are drawn disabled saying why, and the tab bar's Show tab names is drawn disabled saying why, so
/// neither setting changes from where the frame offers it.
#[test]
fn in_touch_mode_the_names_items_change_nothing() {
    let mut harness = bench(OperatingSystem::Nix);
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    let on = [Some(true.into()), Some(true.into())];
    let kept = |harness: &Harness<'_, Bench>| {
        let keeper = &harness.state().keeper;
        [
            keeper.value(&TOOLBAR_LABELS),
            keeper.value(&TOOLS_PANEL_TAB_NAMES),
        ]
    };
    assert_eq!(kept(&harness), on);
    // Its keys too, any it is given.
    let state = harness.state().state(&harness.ctx);
    let labels = registry()
        .action(ActionId::TOOLBAR_LABELS)
        .expect("declared");
    assert!(!labels.enabled(&state));
    // The toolbar menu's item, Shift+F10 on the menu button.
    harness.state_mut().shell.caption_buttons = true;
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Menu").focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F10);
    harness.run();
    let item = harness.get_by_label("Toolbar labels");
    assert!(item.accesskit_node().is_disabled());
    assert_eq!(
        item.accesskit_node().description().as_deref(),
        Some("Touch mode always shows the Toolbar's labels.")
    );
    item.click();
    harness.run();
    assert_eq!(kept(&harness), on);
    harness.key_press(Key::Escape);
    harness.run();
    // The tab bar's ⋮.
    harness.get_by_label("Tab options").click();
    harness.run();
    let item = harness.get_by_label("Show tab names");
    assert!(item.accesskit_node().is_disabled());
    assert_eq!(
        item.accesskit_node().description().as_deref(),
        Some("Touch mode always shows the tabs' names.")
    );
    item.click();
    harness.run();
    assert_eq!(kept(&harness), on);
    assert!(harness.state().shell.to_settings(&harness.ctx).tab_names);
}

/// Decision 94: in Touch mode the Tools panel's own buttons are targets at least 44 points
/// each way, as the design system's are: Collections' ＋ and Import…, and the Export tool's
/// Choose folder.
#[test]
fn in_touch_mode_the_tools_panel_s_own_buttons_are_44_points_at_least() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = bench_with(OperatingSystem::Nix, &settings);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Photos").click();
    harness.run();
    let size = |harness: &Harness<'_, Bench>, name: &str| {
        let rect = harness.get_by_role_and_label(Role::Button, name).rect();
        (rect.width(), rect.height())
    };
    assert_eq!(size(&harness, "New or open"), (44.0, 44.0));
    // The Toolbar's Import… is 56 high; Collections' a text button 44 high.
    let imports = harness.get_all_by_role_and_label(Role::Button, "Import…");
    let heights: Vec<f32> = imports.map(|node| node.rect().height()).collect();
    assert_eq!(heights, [56.0, 44.0]);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(4);
    assert_eq!(size(&harness, "Choose folder"), (44.0, 44.0));
}

/// The bench on `os` in the mode `touch` says, drawn once.
fn in_mode(os: OperatingSystem, touch: bool) -> Harness<'static, Bench> {
    let mode = if touch { Mode::Touch } else { Mode::Standard };
    let settings = Settings {
        mode,
        ..Settings::default()
    };
    let mut harness = bench_with(os, &settings);
    harness.run();
    harness
}

/// Decisions 94 and 114: About in Touch mode is centred in the window below the Toolbar;
/// in Standard in the whole window, as before.
#[test]
fn in_touch_mode_about_is_centred_below_the_toolbar() {
    for touch in [false, true] {
        let mut harness = in_mode(OperatingSystem::Nix, touch);
        press_action(&mut harness, ActionId::ABOUT);
        harness.run();
        let about = harness.get_by_role_and_label(Role::Dialog, "About Apertrust");
        let window = harness.ctx.content_rect();
        let mut below = window;
        below.min.y = toolbar(&harness).bottom();
        let centre = if touch {
            below.center()
        } else {
            window.center()
        };
        let shown = about.rect().center();
        assert!((shown - centre).length() < 1.0, "{touch}: {shown:?}");
        assert!(harness.state().host.0.borrow().dialog.is_none());
    }
}
