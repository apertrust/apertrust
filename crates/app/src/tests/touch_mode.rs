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

//! Touch mode (decision 94): the Interface setting, View › Touch Mode, and the mode the
//! components ask.

use apertrust_ui::Mode;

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
