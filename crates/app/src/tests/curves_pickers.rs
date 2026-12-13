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

//! Curves' Point and Area through the app's frame (decision 120; `docs/tools/curves.md`,
//! Under the curve): each sends `On` with the tab shown as its channel, so it reads at
//! that tab's instance, and a tab chosen while one is on sends `Channel`.

use super::*;

const CURVES: &str = "curves";

const AREA: PhotoModeRef = PhotoModeRef::Tool {
    tool: CURVES,
    mode: "area",
};

/// The bench with the photo open and live and Curves shown, on Luma, what the app sent
/// so far looked at.
fn curves_bench() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let values = photo_values(0.0, harness.state().record.count());
    harness.state().queue(Event::Values(values));
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(CURVES, &ctx);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

fn choose_tab(harness: &mut Harness<'static, Bench>, tab: &str) {
    harness.get_by_role_and_label(Role::Tab, tab).click();
    harness.run();
}

/// Area pressed on the Red tab sends `On` with `red` as its channel; Blue chosen while it
/// is on sends `Channel` with `blue`, and nothing else.
#[test]
fn a_picker_reads_the_tab_shown_and_follows_the_tab_chosen() {
    let mut harness = curves_bench();
    choose_tab(&mut harness, "Red");
    assert_eq!(picker_commands(&mut harness), []);
    harness.get_by_label("Pick an area").click();
    harness.run();
    assert_eq!(
        picker_commands(&mut harness),
        // A plain press, which the session keeps to the picker's one kind.
        [PhotoModeCommand::On {
            mode: AREA,
            area: false,
            keys: PickKeys::default(),
            settings: Vec::new(),
            channel: Some("red"),
        }]
    );
    choose_tab(&mut harness, "Blue");
    assert_eq!(
        picker_commands(&mut harness),
        [PhotoModeCommand::Channel {
            channel: Some("blue"),
        }]
    );
}

/// With no picker on, choosing a tab sends nothing; Point pressed on Luma sends `On` with
/// `luma`.
#[test]
fn a_tab_chosen_with_no_picker_on_sends_nothing() {
    let mut harness = curves_bench();
    choose_tab(&mut harness, "RGB");
    choose_tab(&mut harness, "Luma");
    assert_eq!(picker_commands(&mut harness), []);
    harness.get_by_label("Pick a point").click();
    harness.run();
    let sent = picker_commands(&mut harness);
    assert!(
        matches!(
            sent.as_slice(),
            [PhotoModeCommand::On {
                mode: PhotoModeRef::Tool {
                    tool: CURVES,
                    mode: "point"
                },
                channel: Some("luma"),
                ..
            }]
        ),
        "{sent:?}"
    );
}
