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

//! A tool's setting changed on its page through the app's frame (decision 120): kept,
//! and sent to the session as `PhotoModeCommand::Settings` only where a picker of the tool
//! reads it, with only the settings its pickers read, which the session refuses others of
//! (`docs/pickers.md`, A tool's settings).

use apertrust_tools::processing::crop::{CROP, RATIO_D, RATIO_N, SHOW_GUIDES};
use apertrust_tools::processing::exposure::Exposure;

use super::*;

/// Crop's Show guides, which no picker reads, turned on: kept, and nothing sent, neither
/// it nor Crop's last aspect, which the session would refuse.
#[test]
fn a_setting_no_picker_reads_is_kept_and_sent_nowhere() {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.shell.choose_tab(GEOMETRY);
    bench.shell.set_section_open(CROP, true);
    harness.run();
    harness.state_mut().forget_sent();
    let settings = &harness.state().shell.tool_settings;
    assert!(settings.get(CROP, RATIO_D).is_some() && settings.get(CROP, RATIO_N).is_some());
    harness
        .get_by_role_and_label(Role::Switch, "Show guides")
        .click();
    harness.run();
    let settings = &harness.state().shell.tool_settings;
    assert_eq!(
        settings.get(CROP, SHOW_GUIDES),
        Some(&ControlValue::Bool(true))
    );
    assert_eq!(picker_commands(&mut harness), []);
}

/// Exposure's Picker target, which its picker reads, chosen: sent as `Settings` with the
/// settings Exposure's pickers read, and those alone.
#[test]
fn a_setting_a_picker_reads_is_sent_with_the_pickers_settings_alone() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.set_section_open("exposure", true);
    harness
        .state_mut()
        .shell
        .set_group_open("exposure", "picker", true);
    harness.run();
    harness.state_mut().forget_sent();
    harness
        .get_by_role_and_label(Role::ComboBox, "Picker target")
        .click();
    harness.run();
    harness.get_by_label("Lightness").click();
    harness.run();
    let settings = vec![
        ("lightness", ControlValue::Number(50.0)),
        ("picker_target", ControlValue::Choice(1)),
    ];
    let read: Vec<&str> = (Exposure.definition().pickers.iter())
        .flat_map(|picker| picker.settings.iter().copied())
        .collect();
    assert!(settings.iter().all(|(setting, _)| read.contains(setting)));
    assert_eq!(
        picker_commands(&mut harness),
        [PhotoModeCommand::Settings {
            tool: "exposure",
            settings,
        }]
    );
}
