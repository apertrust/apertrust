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
//! components ask, the names always shown, every dialog inside the main window in Touch
//! mode, Import, Settings, the log window, the name dialogs and About (decision 114), and
//! the jobs window a card under the jobs spinner, modal to nothing.

use apertrust_ui::Locale;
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

/// Settings › Import's Open Import as `window` draws Settings: disabled, its tooltip
/// saying why, where `touch`, else live.
fn open_import_row<S>(window: &mut Harness<'_, S>, touch: bool) {
    let why = "Touch mode always opens Import inside the main window.";
    window.get_by_role_and_label(Role::Tab, "Import").click();
    window.run();
    let combo = window.get_by_role_and_label(Role::ComboBox, "Open Import");
    assert_eq!(combo.accesskit_node().is_disabled(), touch, "{touch}");
    let label = window.get_by_role_and_label(Role::Label, "Open Import");
    let said = label.accesskit_node().description();
    assert_eq!(said.as_deref() == Some(why), touch, "{said:?}");
}

/// The bench on the Mac with Settings opened by Settings…, after View › Touch Mode where
/// `touch`: inside the main window then (decision 114), else in its window in `host`.
fn settings_opened(host: &FakeHost, touch: bool) -> Harness<'static, Dialogged> {
    let mut harness = dialogged(host.clone());
    if touch {
        press_action(&mut harness, ActionId::TOUCH_MODE);
    }
    press_action(&mut harness, ActionId::SETTINGS);
    // The card takes its size from its content, which settles over a few frames.
    harness.run_steps(8);
    harness
}

/// Decision 94: once View › Touch Mode turns Touch mode on, Settings › Import's Open
/// Import is drawn disabled, its tooltip saying why; in Standard it can be changed.
#[test]
fn in_touch_mode_settings_draws_open_import_disabled_saying_why() {
    for touch in [false, true] {
        let host = FakeHost::on(OperatingSystem::Mac);
        let mut harness = settings_opened(&host, touch);
        if touch {
            open_import_row(&mut harness, touch);
        } else {
            open_import_row(&mut host.draw(OperatingSystem::Mac), touch);
        }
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

/// Settings' Toolbar labels and Show tab names as `window` draws Settings: disabled, their
/// tooltips saying why, where `touch`, else live.
fn names_rows<S>(window: &mut Harness<'_, S>, touch: bool) {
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

/// Decision 94: in Touch mode Settings draws Toolbar labels and Show tab names disabled,
/// their tooltips saying Touch mode always shows the names; in Standard they can be changed.
#[test]
fn in_touch_mode_settings_draws_the_names_rows_disabled_saying_why() {
    for touch in [false, true] {
        let host = FakeHost::on(OperatingSystem::Mac);
        let mut harness = settings_opened(&host, touch);
        if touch {
            names_rows(&mut harness, touch);
        } else {
            names_rows(&mut host.draw(OperatingSystem::Mac), touch);
        }
    }
}

/// Settings open in its own window on the Mac, modeless, takes what View › Toolbar Labels
/// and View › Touch Mode change from the main window: Toolbar labels shows off, then the
/// Interface row shows Touch and Open Import is drawn disabled, never waiting for Settings
/// to open again.
#[test]
fn settings_open_beside_the_main_window_shows_what_the_view_menu_changes() {
    let host = FakeHost::on(OperatingSystem::Mac);
    let mut harness = settings_opened(&host, false);
    let mut window = host.draw(OperatingSystem::Mac);
    host.focus(false);
    press_action(&mut harness, ActionId::TOOLBAR_LABELS);
    harness.run();
    window.run();
    let labels = window.get_by_role_and_label(Role::Switch, "Toolbar labels");
    assert_eq!(labels.accesskit_node().toggled(), Some(Toggled::False));
    press_action(&mut harness, ActionId::TOUCH_MODE);
    harness.run();
    window.run();
    let touch = window.get_by_role_and_label(Role::RadioButton, "Touch");
    assert_eq!(touch.accesskit_node().toggled(), Some(Toggled::True));
    open_import_row(&mut window, true);
}

/// Decision 94: in Touch mode a line of pickers leaves its 44-point buttons their room, so
/// Colour calibration's Adaptation tab, whose readout line ends in its picker,
/// is laid inside the Tools panel: nothing past the panel's end, and the Viewer ending
/// where the panel starts, never over it.
#[test]
fn in_touch_mode_a_line_of_pickers_stays_inside_the_tools_panel() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = bench_with(OperatingSystem::Nix, &settings);
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal("colour_calibration", &ctx);
    harness.run();
    let panel = harness
        .get_by_role_and_label(Role::TabList, "Tools panel tabs")
        .rect();
    let picker = harness
        .get_by_role_and_label(Role::Button, "Make an area neutral")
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
    // The Toolbar's Import… is 56 high; Collections' 44 each way, as ＋ is.
    let imports = harness.get_all_by_role_and_label(Role::Button, "Import…");
    let sizes: Vec<(f32, f32)> = imports
        .map(|node| (node.rect().width(), node.rect().height()))
        .collect();
    assert_eq!(sizes[0].1, 56.0);
    assert_eq!(sizes[1], (44.0, 44.0));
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

/// A dialog the bench opens as a person would.
#[derive(Clone, Copy, Debug)]
enum Opens {
    /// Settings, by Settings….
    Settings,
    /// The log window, by Help › Show Log.
    Log,
    /// A name dialog: Save as Preset… of Exposure's presets.
    Name,
}

fn open_dialog(harness: &mut Harness<'static, Bench>, which: Opens) {
    match which {
        Opens::Settings => press_action(harness, ActionId::SETTINGS),
        Opens::Log => press_action(harness, ActionId::SHOW_LOG),
        Opens::Name => {
            let scratch = crate::testing::settings::Folder::new("touch-name-dialog");
            let given = apertrust_base::folders::Given {
                flag: "--user-data-dir",
                folder: scratch.0.clone(),
            };
            let folders = apertrust_base::folders::Folders::find(Some(given), None, false)
                .expect("usable")
                .expect("a folder");
            let ctx = harness.ctx.clone();
            let app = &mut harness.state_mut().app;
            app.shell.presets = crate::presets::Presets::new(Some(folders));
            app.preset("exposure", crate::presets::Item::Save, &ctx);
        }
    }
    // A card takes its size from its content, which settles over a few frames.
    harness.run_steps(8);
}

/// Decisions 94 and 114: in Touch mode Settings, the log window and a name dialog each
/// open inside the main window, below the Toolbar, the host making no window; in Standard
/// each opens in its window as before, nothing drawn inside the main window.
#[test]
fn in_touch_mode_every_dialog_opens_inside_the_main_window() {
    for os in [OperatingSystem::Mac, OperatingSystem::Nix] {
        for which in [Opens::Settings, Opens::Log, Opens::Name] {
            for touch in [false, true] {
                let case = format!("{os:?} {which:?} {touch}");
                let mut harness = in_mode(os, touch);
                open_dialog(&mut harness, which);
                let hosted = harness.state().host.0.borrow();
                let windowed = hosted.dialog.is_some() || hosted.logs > 0;
                drop(hosted);
                assert_eq!(windowed, !touch, "{case}");
                assert_eq!(harness.state().dialogs.inside_shown(), touch, "{case}");
                let below = toolbar(&harness).bottom();
                let drawn: Vec<egui::Rect> = (harness.query_all_by_role(Role::Dialog))
                    .map(|node| node.rect())
                    .collect();
                assert_eq!(drawn.len(), usize::from(touch), "{case}");
                assert!(drawn.iter().all(|r| r.top() >= below), "{case}: {drawn:?}");
            }
        }
    }
}

/// Decisions 94 and 114: in Touch mode, with logging off, the log inside the main window's
/// Open Diagnostics settings… closes the log and opens Settings inside in its place, on
/// General, though Settings waits for no modal dialog, as the log there is.
#[test]
fn in_touch_mode_the_log_s_diagnostics_settings_opens_settings_in_its_place() {
    let mut harness = in_mode(OperatingSystem::Nix, true);
    open_dialog(&mut harness, Opens::Log);
    let dialogs = |harness: &Harness<'_, Bench>| -> Vec<String> {
        (harness.query_all_by_role(Role::Dialog))
            .map(|node| node.accesskit_node().label().unwrap_or_default())
            .collect()
    };
    let log = dialogs(&harness);
    assert_eq!(log.len(), 1, "{log:?}");
    harness.get_by_label("Open Diagnostics settings…").click();
    harness.run_steps(8);
    let shown = dialogs(&harness);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_ne!(shown, log);
    assert!(harness.state().dialogs.inside_shown());
    assert!(harness.state().host.0.borrow().dialog.is_none());
    let page = harness
        .state()
        .keeper
        .value(&settings::registry::SETTINGS_WINDOW_PAGE);
    assert_eq!(page, Some("general".into()));
}

/// Decision 114: a dialog open inside the main window stays there when the mode turns to
/// Standard, until it closes; the next opens in its window.
#[test]
fn a_dialog_inside_stays_there_as_the_mode_turns_to_standard() {
    let mut harness = in_mode(OperatingSystem::Nix, true);
    open_dialog(&mut harness, Opens::Settings);
    let ctx = harness.ctx.clone();
    let app = &mut harness.state_mut().app;
    set_in_settings(
        &mut app.shell,
        &mut app.keeper,
        INTERFACE_MODE.id,
        "standard",
        &ctx,
    );
    harness.run();
    assert_eq!(harness.state().shell.mode, Mode::Standard);
    assert!(harness.state().dialogs.inside_shown());
    assert!(harness.state().host.0.borrow().dialog.is_none());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!harness.state().dialogs.inside_shown());
    open_dialog(&mut harness, Opens::Settings);
    let hosted = harness.state().host.0.borrow();
    assert_eq!(hosted.dialog.as_ref().map(|d| d.id()), Some("settings"));
}

/// Decisions 94 and 114: while a dialog is inside the main window the Toolbar's actions
/// rest, and what the scrim covers is hidden from screen readers, as under a task there.
#[test]
fn a_dialog_inside_holds_the_main_window_as_a_task_there_does() {
    let mut harness = in_mode(OperatingSystem::Nix, true);
    open_dialog(&mut harness, Opens::Settings);
    let state = harness.state().state(&harness.ctx);
    assert!(state.inside && state.modal && state.dialog_window);
    let import = harness.get_by_role_and_label(Role::Button, "Import…");
    assert!(!import.accesskit_node().is_disabled(), "drawn as at rest");
    import.click();
    harness.run();
    assert!(harness.state().shell.inside.is_none(), "Import rests");
    // The Tools panel's Photos tab, beside Settings' Photos page, which stays.
    let hidden = |node: egui_kittest::Node<'_>| {
        let mut at = Some(node.accesskit_node());
        let mut hidden = false;
        while let Some(node) = at {
            hidden |= node.is_hidden();
            at = node.parent();
        }
        hidden
    };
    let photos: Vec<bool> = (harness.query_all_by_role_and_label(Role::Tab, "Photos"))
        .map(hidden)
        .collect();
    assert_eq!(photos.len(), 2);
    assert!(
        photos.contains(&true) && photos.contains(&false),
        "{photos:?}"
    );
}

/// Presses Tab, or Shift+Tab with `modifiers`, until the focus comes back to the stop the
/// first press reached, round every stop and past the wrap, the focus in the dialog named
/// `name` at each.
fn tab_round(harness: &mut Harness<'_, Bench>, modifiers: Modifiers, name: &str) {
    let focused = |harness: &Harness<'_, Bench>| {
        (harness.query_by(|node| node.is_focused())).map(|node| node.accesskit_node().id())
    };
    let mut first = None;
    for _ in 0..200 {
        harness.key_press_modifiers(modifiers, Key::Tab);
        harness.run();
        assert!(focus_in_dialog(harness, name), "{name} {modifiers:?}");
        let at = focused(harness);
        if first.is_none() {
            first = at;
        } else if at == first {
            return;
        }
    }
    panic!("{name} {modifiers:?}: the focus never came round");
}

/// Decision 114: Tab and Shift+Tab keep the focus among the stops of a dialog inside the
/// main window, Settings in Touch mode, round all of them, never walking the Toolbar or the
/// Tools panel under its scrim; F6's regions rest under it.
#[test]
fn inside_the_main_window_tab_stays_inside_a_dialog() {
    let mut harness = in_mode(OperatingSystem::Nix, true);
    open_dialog(&mut harness, Opens::Settings);
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        tab_round(&mut harness, modifiers, "Settings");
    }
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        harness.key_press_modifiers(modifiers, Key::F6);
        harness.run();
        assert!(focus_in_dialog(&harness, "Settings"), "F6 {modifiers:?}");
    }
}

/// Decision 114: on the Mac Close Window closes the window with the system's focus: the
/// jobs window while it has it, Settings inside the main window staying, then Settings
/// once the main window has it again.
#[test]
fn close_window_closes_a_dialog_inside_only_while_the_main_window_has_the_focus() {
    let host = FakeHost::default();
    let mut harness = settings_opened(&host, true);
    assert!(harness.state().dialogs.inside_shown());
    host.0.borrow_mut().jobs = Some(dialog_host::Shown {
        form: dialog_host::Form::Modeless,
        focused: true,
    });
    harness.input_mut().focused = false;
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    harness.run();
    assert!(host.0.borrow().jobs_closing);
    assert!(harness.state().dialogs.inside_shown(), "Settings stays");
    host.0.borrow_mut().jobs_closing = false;

    host.0.borrow_mut().jobs.as_mut().expect("open").focused = false;
    harness.input_mut().focused = true;
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    harness.run();
    assert!(!host.0.borrow().jobs_closing);
    assert!(!harness.state().dialogs.inside_shown(), "Settings closes");
}

/// Decision 114: with Settings inside the main window and Help › Show Log's log card over
/// it, Close Window closes the card on top, the log, and Settings stays.
#[test]
fn close_window_closes_the_card_on_top_inside_the_main_window() {
    let host = FakeHost::default();
    let mut harness = settings_opened(&host, true);
    press_action(&mut harness, ActionId::SHOW_LOG);
    harness.run();
    let dialogs = |harness: &Harness<'_, Dialogged>| -> Vec<String> {
        (harness.query_all_by_role(Role::Dialog))
            .map(|node| node.accesskit_node().label().unwrap_or_default())
            .collect()
    };
    // On the Mac Settings is named for its page.
    assert_eq!(dialogs(&harness), ["General", "Log"]);
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    harness.run();
    assert_eq!(dialogs(&harness), ["General"]);
}

/// Settings inside the main window in Touch mode: a Cache limit typed on Storage and left
/// there, with no Return, is kept as Close Window closes the card, as in its window; with
/// Escape pressed first the field reverts, the card staying, and the setting keeps its
/// value as the card closes.
#[test]
fn a_value_typed_in_settings_inside_is_kept_as_close_window_closes_it() {
    use apertrust_engine::settings::registry::CACHE_LIMIT;
    let field = "Cache limit, in GB";
    for escape in [false, true] {
        let host = FakeHost::default();
        let mut harness = settings_opened(&host, true);
        let before = harness.state().keeper.value(&CACHE_LIMIT);
        harness.get_by_role_and_label(Role::Tab, "Storage").click();
        harness.run();
        harness
            .get_by_role_and_label(Role::TextInput, field)
            .focus();
        harness.run();
        harness
            .get_by_role_and_label(Role::TextInput, field)
            .type_text("8");
        harness.run();
        assert_eq!(harness.state().keeper.value(&CACHE_LIMIT), before);
        if escape {
            harness.key_press(Key::Escape);
            harness.run();
            assert!(
                harness.state().dialogs.inside_shown(),
                "Escape is the field's"
            );
        }
        press_action(&mut harness, ActionId::CLOSE_WINDOW);
        harness.run();
        assert!(!harness.state().dialogs.inside_shown(), "{escape}");
        let kept = if escape { before } else { Some(8.0.into()) };
        assert_eq!(harness.state().keeper.value(&CACHE_LIMIT), kept, "{escape}");
    }
}

/// Decision 114: with Settings inside the main window and Help › Show Log's log card over
/// it, Tab and Shift+Tab go round the log's stops only, never Settings' under it.
#[test]
fn tab_stays_among_the_stops_of_the_card_on_top() {
    let host = FakeHost::default();
    let mut harness = settings_opened(&host, true);
    press_action(&mut harness, ActionId::SHOW_LOG);
    harness.run();
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        tab_round(&mut harness, modifiers, "Log");
    }
}

/// Decision 114: on the Mac in Touch mode, with Import inside the main window and Help ›
/// Show Log's log card over it, the card takes the keys: Escape is the log's, which it
/// closes nothing with, as in its window, Import staying under it, and Tab stays in the log.
#[test]
fn a_card_over_a_task_inside_takes_the_keys() {
    let mut harness = in_mode(OperatingSystem::Mac, true);
    press_action(&mut harness, ActionId::IMPORT);
    harness.run();
    assert!(harness.state().shell.inside.is_some());
    press_action(&mut harness, ActionId::SHOW_LOG);
    harness.run();
    assert!(harness.state().dialogs.inside_shown());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.state().shell.inside.is_some(), "Import stays");
    assert!(harness.state().dialogs.inside_shown(), "the log stays");
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        harness.key_press_modifiers(modifiers, Key::Tab);
        harness.run();
        assert!(focus_in_dialog(&harness, "Log"), "{modifiers:?}");
    }
}

/// Decision 114: in Touch mode the log card inside the main window is modal beside the jobs
/// window, modeless in its own window: Import rests under it.
#[test]
fn the_log_inside_is_modal_beside_the_jobs_window() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    press_action(&mut harness, ActionId::TOUCH_MODE);
    host.0.borrow_mut().jobs = Some(dialog_host::Shown {
        form: dialog_host::Form::Modeless,
        focused: false,
    });
    press_action(&mut harness, ActionId::SHOW_LOG);
    harness.run();
    assert!(harness.state().dialogs.inside_shown());
    assert!(harness.state().state(&harness.ctx).modal);
    press_action(&mut harness, ActionId::IMPORT);
    harness.run();
    assert!(harness.state().shell.inside.is_none(), "Import rests");
    assert!(host.0.borrow().dialog.is_none());
}

/// Decision 114: Settings inside the main window in Touch mode, at 1440 by 900 in the dark
/// theme: on its panel centred over the dimmed view below the Toolbar, its title and close
/// at its top.
#[test]
fn settings_inside_the_main_window_looks_as_its_snapshot_shows() {
    let settings = Settings {
        mode: Mode::Touch,
        // Language's changed mark compares with the language the test machine runs in:
        // Polish, which none of them does, shows it on every one.
        locale: Some(Locale::Pl),
        ..Settings::default()
    };
    let mut harness = bench_in(
        OperatingSystem::Nix,
        &settings,
        egui::vec2(1440.0, 900.0),
        1.0,
    );
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    harness.run();
    let title = apertrust_ui::Translator::new(Locale::Pl).text("action-settings");
    harness.get_by_role_and_label(Role::Dialog, &title);
    harness.snapshot("settings-inside-touch-dark");
}

/// Whether `node` is inside the dialog named `name`.
fn in_dialog(node: &egui_kittest::Node<'_>, name: &str) -> bool {
    let mut at = node.accesskit_node().parent();
    while let Some(node) = at {
        if node.role() == Role::Dialog && node.label().as_deref() == Some(name) {
            return true;
        }
        at = node.parent();
    }
    false
}

/// Decision 94: Settings inside the main window in Touch mode takes Touch mode's sizes: on
/// General every row's control, and each part of one a finger presses, is a target 44
/// points each way at least, as is its footer's Help, on Close's line, Find a setting and
/// each page's tab in the toolbar 44 high at least, and nothing in the dialog runs past its
/// card's sides.
#[test]
fn in_touch_mode_settings_controls_are_44_point_targets_inside_its_card() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = bench_in(
        OperatingSystem::Nix,
        &settings,
        egui::vec2(1440.0, 900.0),
        1.0,
    );
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    harness.run();
    let card = harness
        .get_by_role_and_label(Role::Dialog, "Settings")
        .rect();
    let general = harness.get_by_role_and_label(Role::Tab, "General").rect();
    let find = harness
        .get_by_role_and_label(Role::TextInput, "Find a setting")
        .rect();
    for tab in harness.query_all_by_role(Role::Tab) {
        assert!(tab.rect().height() >= 44.0, "{:?}", tab.rect());
    }
    assert!(find.height() >= 44.0, "Find a setting: {find:?}");
    let parts: Vec<(String, egui::Rect, bool)> = harness
        .query_all(egui_kittest::kittest::By::new().predicate(|_| true))
        .filter(|node| {
            node.accesskit_node().bounding_box().is_some() && in_dialog(node, "Settings")
        })
        .map(|node| {
            let at = node.accesskit_node();
            let name = format!("{:?} {}", at.role(), at.label().unwrap_or_default());
            let control = at.data().supports_action(egui::accesskit::Action::Focus)
                && at.role() != Role::Label
                && at.label().as_deref() != Some("Close")
                && node.rect().top() >= general.bottom()
                && node.rect().top() != find.top();
            (name, node.rect(), control)
        })
        .collect();
    let controls: Vec<_> = parts.iter().filter(|(.., control)| *control).collect();
    assert!(controls.len() > 20, "General's controls: {controls:?}");
    let small: Vec<_> = (controls.iter())
        .filter(|(_, rect, _)| rect.width() < 44.0 || rect.height() < 44.0)
        .collect();
    assert!(small.is_empty(), "smaller than a target: {small:?}");
    let help = harness.get_by_role_and_label(Role::Button, "Help").rect();
    let close = (harness.query_all_by_role_and_label(Role::Button, "Close"))
        .map(|close| close.rect())
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the footer's Close");
    assert_eq!(help.center().y, close.center().y, "Help on Close's line");
    assert!(
        help.width() >= 44.0 && help.height() >= 44.0,
        "Help: {help:?}"
    );
    let over: Vec<_> = (parts.iter())
        .filter(|(_, rect, _)| rect.left() < card.left() - 0.5 || rect.right() > card.right() + 0.5)
        .collect();
    assert!(over.is_empty(), "past the card's sides {card:?}: {over:?}");
}

/// The bench on Linux in the mode `touch` says, a 6000 × 4000 photo open and an export of
/// the user's running, which turns the spinner and opens nothing.
fn exporting(touch: bool) -> Harness<'static, Bench> {
    let mut harness = in_mode(OperatingSystem::Nix, touch);
    harness.state().open_sized([6000, 4000]);
    start_export(&mut harness);
    harness.run();
    harness
}

/// The jobs card drawn inside the main window, if open.
fn jobs_card(harness: &Harness<'_, Bench>) -> Option<egui::Rect> {
    let card = harness.query_by_role_and_label(Role::Dialog, "Jobs");
    card.map(|card| card.rect())
}

/// Decision 94: in Touch mode the spinner opens the jobs window as a card hung under it,
/// below the Toolbar, its end on the spinner's, the host making no window; in Standard it
/// opens the host's window, as before.
#[test]
fn in_touch_mode_the_spinner_opens_the_jobs_card_under_it_with_no_window() {
    for touch in [false, true] {
        let mut harness = exporting(touch);
        let spinner = harness.get_by_role_and_label(Role::Button, "Jobs").rect();
        harness.get_by_role_and_label(Role::Button, "Jobs").click();
        harness.run();
        let hosted = harness.state().host.0.borrow();
        assert_eq!(hosted.jobs_opened.len(), usize::from(!touch), "{touch}");
        drop(hosted);
        assert_eq!(harness.state().dialogs.jobs_card_shown(), touch, "{touch}");
        let card = jobs_card(&harness);
        assert_eq!(card.is_some(), touch, "{touch}");
        if let Some(card) = card {
            let below = toolbar(&harness).bottom();
            assert!(card.top() >= below && card.top() - below < 8.0, "{card:?}");
            assert!(
                (card.right() - spinner.right()).abs() < 1.0,
                "{card:?} {spinner:?}"
            );
        }
    }
}

/// Decision 94: while the jobs card is open the photo still takes input, as with nothing
/// open: a press on it leaves the card open, a right-click opens its menu and the view's
/// keys zoom it; the main window's actions are not held.
#[test]
fn in_touch_mode_the_photo_takes_input_while_the_jobs_card_is_open() {
    let mut harness = exporting(true);
    harness.get_by_role_and_label(Role::Button, "Jobs").click();
    harness.run();
    let state = harness.state().state(&harness.ctx);
    assert!(!(state.inside || state.modal || state.dialog || state.dialog_window));
    let card = jobs_card(&harness).expect("open");
    let at = egui::pos2(card.center().x, card.bottom() + 200.0);
    harness.hover_at(at);
    frame(&mut harness, [pointer(at, true), pointer(at, false)]);
    harness.run();
    assert!(jobs_card(&harness).is_some(), "a press elsewhere closed it");
    right_click_at(&mut harness, at);
    harness.get_by_role_and_label(Role::Menu, "Photo");
    harness.key_press(Key::Escape);
    harness.run();
    let before = harness.state().shell.zoom.zoomed.scale;
    press_action(&mut harness, ActionId::ZOOM_100);
    harness.run();
    assert_ne!(harness.state().shell.zoom.zoomed.scale, before);
    assert!(jobs_card(&harness).is_some());
}

/// Decision 94: in Touch mode a second press on the spinner closes the jobs card, and the
/// next opens it again; closed by the spinner, View › Jobs opens it and, pressed again,
/// leaves it open; the host makes no window all along.
#[test]
fn in_touch_mode_the_spinner_closes_the_jobs_card() {
    let mut harness = exporting(true);
    for open in [true, false, true, false] {
        harness.get_by_role_and_label(Role::Button, "Jobs").click();
        harness.run();
        assert_eq!(jobs_card(&harness).is_some(), open, "{open}");
    }
    for _ in 0..2 {
        press_action(&mut harness, ActionId::SHOW_JOBS);
        harness.run();
        assert!(jobs_card(&harness).is_some());
    }
    let hosted = harness.state().host.0.borrow();
    assert!(hosted.jobs_opened.is_empty() && hosted.jobs.is_none());
}

/// The spinner's expanded state, as screen readers hear it: whether the card it hangs is
/// open, none where it opens a window.
fn spinner_expanded(harness: &Harness<'_, Bench>) -> Option<bool> {
    let spinner = harness.get_by_role_and_label(Role::Button, "Jobs");
    spinner.accesskit_node().data().is_expanded()
}

/// Issue #1120: in Touch mode the spinner reports the card expanded while it is open and
/// collapsed while it is not, opened from the spinner or View › Jobs and closed from the
/// spinner; in Standard, where it opens a window, neither.
#[test]
fn in_touch_mode_the_spinner_says_whether_the_jobs_card_is_open() {
    let mut harness = exporting(false);
    assert_eq!(spinner_expanded(&harness), None);
    harness.get_by_role_and_label(Role::Button, "Jobs").click();
    harness.run();
    assert_eq!(spinner_expanded(&harness), None, "the host's window");

    let mut harness = exporting(true);
    assert_eq!(spinner_expanded(&harness), Some(false));
    for open in [true, false] {
        harness.get_by_role_and_label(Role::Button, "Jobs").click();
        harness.run();
        assert_eq!(jobs_card(&harness).is_some(), open);
        assert_eq!(spinner_expanded(&harness), Some(open), "{open}");
    }
    press_action(&mut harness, ActionId::SHOW_JOBS);
    harness.run();
    assert_eq!(spinner_expanded(&harness), Some(true), "View › Jobs");
}

/// Whether the focus is on the jobs card's first stop, the first of its widgets that takes
/// the focus.
fn on_first_stop(harness: &Harness<'_, Bench>) -> bool {
    let card = harness.get_by_role_and_label(Role::Dialog, "Jobs");
    let focus = egui::accesskit::Action::Focus;
    let mut stops = card.query_all_by(|node| node.data().supports_action(focus));
    stops.next().is_some_and(|stop| stop.is_focused())
}

/// Issue #1120: in Touch mode the jobs card opened from a key, Space or Enter on the
/// spinner or View › Jobs's shortcut, takes the focus to its first stop, and closed from
/// the spinner gives it back to the spinner; a tap on the spinner leaves the focus where it
/// was.
#[test]
fn in_touch_mode_the_jobs_card_opened_from_a_key_takes_the_focus() {
    let mut harness = exporting(true);
    for key in [Key::Space, Key::Enter] {
        harness.get_by_role_and_label(Role::Button, "Jobs").focus();
        harness.run();
        press_in_frame(&mut harness, Modifiers::NONE, key);
        harness.run();
        assert!(jobs_card(&harness).is_some(), "{key:?} opened it");
        assert!(on_first_stop(&harness), "{key:?}: the card's first stop");
        harness.get_by_role_and_label(Role::Button, "Jobs").click();
        harness.run();
        assert!(jobs_card(&harness).is_none(), "the spinner closed it");
        let spinner = harness.get_by_role_and_label(Role::Button, "Jobs");
        assert!(spinner.is_focused(), "{key:?}: given back to the spinner");
    }

    harness
        .get_by_role_and_label(Role::Button, "Import…")
        .focus();
    harness.run();
    press_action(&mut harness, ActionId::SHOW_JOBS);
    harness.run();
    assert!(jobs_card(&harness).is_some());
    assert!(on_first_stop(&harness), "View › Jobs's shortcut");
    harness.get_by_role_and_label(Role::Button, "Jobs").click();
    harness.run();
    assert!(jobs_card(&harness).is_none());

    harness
        .get_by_role_and_label(Role::Button, "Import…")
        .focus();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Jobs").click();
    harness.run();
    assert!(jobs_card(&harness).is_some());
    assert!(!focus_in_dialog(&harness, "Jobs"), "a tap took the focus");
}

/// Issue #1120: in Touch mode the jobs card opened by View › Jobs's shortcut under a modal
/// card, a name dialog, leaves the focus in the dialog, which keeps the keys.
#[test]
fn in_touch_mode_the_jobs_card_opened_under_a_modal_card_leaves_it_the_focus() {
    let mut harness = exporting(true);
    open_dialog(&mut harness, Opens::Name);
    harness.run();
    let before = focused(&harness);
    assert!(before.is_some(), "the name dialog's field has the focus");
    press_action(&mut harness, ActionId::SHOW_JOBS);
    harness.run();
    assert!(jobs_card(&harness).is_some());
    assert_eq!(focused(&harness), before, "the jobs card took the focus");
}

/// Two jobs, an export running, which the card can cancel, and a finished one, which
/// Clear Finished takes away.
fn running_and_finished(harness: &mut Harness<'static, Bench>) {
    use apertrust_engine::jobs::{Queue, State};
    let [finished, running] = crate::testing::jobs::ids(2)[..] else {
        unreachable!("two asked for");
    };
    for event in [
        crate::testing::jobs::added(finished, Queue::UserExport, None),
        crate::testing::jobs::ended(finished, State::Finished, None),
        crate::testing::jobs::added(running, Queue::UserExport, None),
    ] {
        harness.state().queue(event);
    }
    harness.run();
}

/// The label of the widget with the focus, and whether it is on the jobs card.
fn focused_on_card(harness: &Harness<'_, Bench>) -> Option<(String, bool)> {
    let focused = harness.query_by(|node| node.is_focused())?;
    let label = focused.accesskit_node().label().unwrap_or_default();
    Some((label, focus_in_dialog(harness, "Jobs")))
}

/// Decision 94: a keyboard reaches the jobs card, modal to nothing, as the main window's
/// own: Tab walks into its ✕ and Clear Finished among the window's stops, and F6 takes the
/// focus to the card as a region of its own after the Toolbar, from where Tab goes on to
/// its ✕ and Clear Finished.
#[test]
fn in_touch_mode_tab_and_f6_reach_the_jobs_card() {
    let mut harness = in_mode(OperatingSystem::Nix, true);
    running_and_finished(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Jobs").click();
    harness.run();
    assert!(jobs_card(&harness).is_some());
    // Pressed until it reaches the card, then each label reached on it, `steps` presses
    // in all.
    let reach = |harness: &mut Harness<'static, Bench>, key: Key, steps: usize| {
        let mut reached = Vec::new();
        for _ in 0..steps {
            press_in_frame(harness, Modifiers::NONE, key);
            harness.run();
            if let Some((label, true)) = focused_on_card(harness) {
                reached.push(label);
            }
        }
        reached
    };
    let reached = reach(&mut harness, Key::Tab, 80);
    let has = |reached: &[String], name: &str| reached.iter().any(|label| label == name);
    assert!(
        has(&reached, "Cancel") && has(&reached, "Clear Finished"),
        "{reached:?}"
    );

    harness.key_press(Key::Escape);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Import…")
        .focus();
    harness.run();
    assert!(!focus_in_dialog(&harness, "Jobs"));
    press_in_frame(&mut harness, Modifiers::NONE, Key::F6);
    harness.run();
    assert!(focus_in_dialog(&harness, "Jobs"), "F6 from the Toolbar");
    let reached = reach(&mut harness, Key::Tab, 4);
    assert!(
        has(&reached, "Cancel") && has(&reached, "Clear Finished"),
        "{reached:?}"
    );
    assert!(jobs_card(&harness).is_some());
}

/// Decision 94: in a window narrow enough for the jobs card to cover the viewer bar's
/// controls, 1024 points wide, F6 from the Toolbar takes the focus to the card, not to a
/// control hidden under it, and Tab reaches none of those either.
#[test]
fn in_a_narrow_window_f6_reaches_the_jobs_card_and_nothing_under_it() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = bench_in(
        OperatingSystem::Nix,
        &settings,
        egui::vec2(1024.0, 600.0),
        1.0,
    );
    harness.run();
    harness.state().open_sized([6000, 4000]);
    start_export(&mut harness);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Jobs").click();
    harness.run();
    let card = jobs_card(&harness).expect("open");
    let under = |harness: &Harness<'_, Bench>| {
        let focused = harness.query_by(|node| node.is_focused());
        focused.is_some_and(|node| card.contains(node.rect().center()))
            && !focus_in_dialog(harness, "Jobs")
    };
    harness
        .get_by_role_and_label(Role::Button, "Import…")
        .focus();
    harness.run();
    press_in_frame(&mut harness, Modifiers::NONE, Key::F6);
    harness.run();
    assert!(focus_in_dialog(&harness, "Jobs"), "F6 from the Toolbar");
    for _ in 0..80 {
        press_in_frame(&mut harness, Modifiers::NONE, Key::Tab);
        harness.run();
        assert!(!under(&harness), "Tab reached a control under the card");
    }
}

/// Decision 94: the jobs card closed from the keyboard, by Space on its Close, gives the
/// focus back to what had it before F6 took it to the card.
#[test]
fn in_touch_mode_closing_the_jobs_card_from_the_keyboard_gives_the_focus_back() {
    let mut harness = exporting(true);
    harness.get_by_role_and_label(Role::Button, "Jobs").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Import…")
        .focus();
    harness.run();
    press_in_frame(&mut harness, Modifiers::NONE, Key::F6);
    harness.run();
    for _ in 0..8 {
        if focused_on_card(&harness).is_some_and(|(label, _)| label == "Close") {
            break;
        }
        press_in_frame(&mut harness, Modifiers::NONE, Key::Tab);
        harness.run();
    }
    assert_eq!(
        focused_on_card(&harness),
        Some(("Close".to_owned(), true)),
        "Tab to the card's Close"
    );
    press_in_frame(&mut harness, Modifiers::NONE, Key::Space);
    harness.run();
    assert!(jobs_card(&harness).is_none(), "Space on Close closed it");
    let focused = harness.query_by(|node| node.is_focused());
    let label = focused.and_then(|node| node.accesskit_node().label());
    assert_eq!(label.as_deref(), Some("Import…"));
}

/// Decision 94: the jobs card in Touch mode, at 1440 by 900 in the dark theme, an import
/// queued that opened it: hung under the spinner below the Toolbar, with no scrim. Queued,
/// its row has no Show in Finder, whose words are the platform's.
#[test]
fn the_jobs_card_looks_as_its_snapshot_shows() {
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = bench_in(
        OperatingSystem::Nix,
        &settings,
        egui::vec2(1440.0, 900.0),
        1.0,
    );
    harness.run();
    let job = crate::testing::jobs::ids(1)[0];
    harness
        .state()
        .queue(crate::testing::jobs::import_added(job, 3, 7, None));
    harness.run();
    jobs_card(&harness).expect("opened by itself");
    harness.snapshot("jobs-card-touch-dark");
}
