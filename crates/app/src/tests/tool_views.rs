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

//! The View through the app's frame (decision 107, rule 6): Esc, Select's key, turns the
//! one on off.

use super::*;

/// The bench with the photo open and live, the Tone equalizer's View `zones` on where
/// `zones` says, what the app sent so far looked at.
fn viewing(zones: bool) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Mac);
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values.tools.iter().position(|t| t.tool == "tone_equalizer");
    values.tools[at.expect("the Tone equalizer among the tools")].view = zones.then_some("zones");
    harness.state().queue(Event::Values(values));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// Esc sends `ShowView(None)` while a view is on, and nothing of a view while none is.
#[test]
fn esc_turns_the_view_on_off() {
    for zones in [true, false] {
        let mut harness = viewing(zones);
        harness.key_press(Key::Escape);
        harness.run();
        let views: Vec<Command> = (harness.state().commands().into_iter())
            .filter(|command| matches!(command, Command::ShowView(_)))
            .collect();
        let expected = if zones {
            vec![Command::ShowView(None)]
        } else {
            Vec::new()
        };
        assert_eq!(views, expected, "zones on: {zones}");
    }
}
