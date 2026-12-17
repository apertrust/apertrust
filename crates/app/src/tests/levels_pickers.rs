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

//! Levels' pickers through the app's frame (decision 120; `docs/tools/levels.md`, The
//! pickers): Black, Grey and White and Fit to an area send `On`, and Whole photo `Once`
//! over the whole photo, each with the tab shown as its channel, so the session reads it at
//! that tab's instance; a tab chosen while one is on sends `Channel`.

use apertrust_engine::session::Region;

use super::*;

const LEVELS: &str = "levels";

fn mode(picker: &'static str) -> PhotoModeRef {
    PhotoModeRef::Tool {
        tool: LEVELS,
        mode: picker,
    }
}

/// The bench with the photo open and live and Levels shown, on Luma, what the app sent so
/// far looked at.
fn levels_bench() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let values = photo_values(0.0, harness.state().record.count());
    harness.state().queue(Event::Values(values));
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(LEVELS, &ctx);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

fn choose_tab(harness: &mut Harness<'static, Bench>, tab: &str) {
    harness.get_by_role_and_label(Role::Tab, tab).click();
    harness.run();
}

/// Each of the four tabs: a point picker pressed sends `On` with the tab as its channel,
/// as a point, and Fit to an area as the one kind it takes.
#[test]
fn a_picker_reads_the_tab_shown() {
    let mut harness = levels_bench();
    for (tab, id) in [
        ("Luma", "luma"),
        ("Red", "red"),
        ("Green", "green"),
        ("Blue", "blue"),
    ] {
        choose_tab(&mut harness, tab);
        // A tab chosen with a picker on only re-reads it (the next test).
        harness.state_mut().forget_sent();
        for (name, picker) in [
            ("Pick black", "black"),
            ("Pick grey", "grey"),
            ("Pick white", "white"),
            ("Fit to an area", "fit_area"),
        ] {
            harness.get_by_role_and_label(Role::Button, name).click();
            harness.run();
            assert_eq!(
                picker_commands(&mut harness),
                [PhotoModeCommand::On {
                    mode: mode(picker),
                    area: false,
                    keys: PickKeys::default(),
                    settings: Vec::new(),
                    channel: Some(id),
                }],
                "{tab} {name}"
            );
            // The app shows it on at once; the next press of another is `On` again.
            harness.state_mut().forget_sent();
        }
    }
}

/// Whole photo reads once over the whole photo with the tab shown as its channel, and
/// leaves no picker on.
#[test]
fn whole_photo_reads_once_the_tab_shown() {
    let mut harness = levels_bench();
    for (tab, id) in [("Luma", "luma"), ("Red", "red"), ("Blue", "blue")] {
        choose_tab(&mut harness, tab);
        harness
            .get_by_role_and_label(Role::Button, "Fit to the whole photo")
            .click();
        harness.run();
        assert_eq!(
            picker_commands(&mut harness),
            [PhotoModeCommand::Once {
                mode: mode("whole_photo"),
                region: Region::Area([0.0, 0.0, 1.0, 1.0]),
                keys: PickKeys::default(),
                settings: Vec::new(),
                channel: Some(id),
            }],
            "{tab}"
        );
        assert_eq!(harness.state().mirror.pickers.active(), None);
    }
}

/// A tab chosen while a Levels picker is on sends `Channel` with the new tab.
#[test]
fn a_tab_chosen_while_a_picker_is_on_sends_channel() {
    let mut harness = levels_bench();
    harness
        .get_by_role_and_label(Role::Button, "Pick white")
        .click();
    harness.run();
    picker_commands(&mut harness);
    choose_tab(&mut harness, "Green");
    assert_eq!(
        picker_commands(&mut harness),
        [PhotoModeCommand::Channel {
            channel: Some("green"),
        }]
    );
}
