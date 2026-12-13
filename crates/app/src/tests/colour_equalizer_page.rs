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

//! The Colour equalizer's page through the app's frame: its Options group is one group
//! under every tab, and its Curve smoothing row shows in it on the Hue tab alone, as darktable's
//! `gui_changed` shows it (`docs/tools/colour-equalizer.md`).

use super::*;

/// Whether the Curve smoothing slider is drawn, with the tool's Options group open and the tab
/// `tab` chosen on the Adjust tab of the Tools panel.
fn curve_smoothing_on(tab: &str) -> bool {
    let folder = crate::testing::settings::Folder::new("colour-equalizer-curve-smoothing");
    let mut harness = tools_panel(&folder);
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(ADJUST);
    shell.set_section_open("colour_equalizer", true);
    shell.toggle_group("colour_equalizer", "options");
    harness.run();
    if tab != "Hue" {
        harness.get_by_role_and_label(Role::Tab, tab).click();
        harness.run();
    }
    // Options is there on every tab, whichever row it holds.
    harness.get_by_role_and_label(Role::Slider, "White point");
    harness
        .query_by_role_and_label(Role::Slider, "Curve smoothing")
        .is_some()
}

#[test]
fn curve_smoothing_shows_on_the_hue_tab_only() {
    assert_eq!(
        ["Hue", "Saturation", "Lightness"].map(curve_smoothing_on),
        [true, false, false]
    );
}
