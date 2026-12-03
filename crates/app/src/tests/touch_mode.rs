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
//! components ask, and Import inside the main window in Touch mode (decision 114).

use apertrust_ui::Mode;
use apertrust_ui::components::ImportWindow;

use super::*;
use crate::settings::registry::INTERFACE_MODE;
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
