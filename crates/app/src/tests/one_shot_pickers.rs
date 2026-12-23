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

//! A one-shot picker's button through the app's frame (decision 120; `docs/pickers.md`,
//! A one-shot pick): Colour Balance's Fit white point, a wand on the Tonal ranges group's
//! header, sends `PhotoModeCommand::Once` over the whole photo, never `On`, and shows no
//! picker on, the group closed or open.

use apertrust_engine::session::Region;

use super::*;

const COLOUR_BALANCE: &str = "colour_balance";

/// Tonal ranges, the options group whose header Fit white point is on.
const TONAL_RANGES: &str = "tonal_ranges";

/// Fit white point's button, by its name.
const FIT_WHITE_POINT: &str = "Fit white point";

/// The bench with the photo open and live and Colour Balance shown, on Master with Tonal
/// ranges closed, what the app sent so far looked at.
fn fit_bench() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    let values = photo_values(0.0, harness.state().record.count());
    harness.state().queue(Event::Values(values));
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(COLOUR_BALANCE, &ctx);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// A press on Fit white point, the wand on Tonal ranges' header, sends `Once` over the
/// whole photo, with no keys, settings or channel, and no `On`, the group left closed; the
/// app shows no picker on after it, and the button is a plain button, never toggled.
#[test]
fn fit_white_point_sends_once_over_the_whole_photo() {
    let mut harness = fit_bench();
    assert!(
        !harness
            .state()
            .shell
            .group_open(COLOUR_BALANCE, TONAL_RANGES)
    );
    let button = harness.get_by_role_and_label(Role::Button, FIT_WHITE_POINT);
    assert_eq!(button.accesskit_node().toggled(), None);
    assert!(!button.accesskit_node().is_disabled());
    button.click();
    harness.run();
    let mode = PhotoModeRef::Tool {
        tool: COLOUR_BALANCE,
        mode: "fit_white_point",
    };
    assert_eq!(
        picker_commands(&mut harness),
        [PhotoModeCommand::Once {
            mode,
            region: Region::Area([0.0, 0.0, 1.0, 1.0]),
            keys: PickKeys::default(),
            settings: Vec::new(),
            channel: None,
        }]
    );
    assert_eq!(harness.state().mirror.pickers.active(), None);
    assert_eq!(harness.state().mirror.photo_modes.active(), None);
    assert!(
        !harness
            .state()
            .shell
            .group_open(COLOUR_BALANCE, TONAL_RANGES),
        "the wand left the group closed"
    );
    let button = harness.get_by_role_and_label(Role::Button, FIT_WHITE_POINT);
    assert_eq!(button.accesskit_node().toggled(), None);
}

/// Fit white point's wand sits on the Tonal ranges header, below Master's rows and not at
/// their top, and a press on the header's title opens the group without sending the pick.
#[test]
fn fit_white_point_is_the_wand_on_tonal_ranges_header() {
    let mut harness = fit_bench();
    let button = harness.get_by_role_and_label(Role::Button, FIT_WHITE_POINT);
    let brightness = harness.get_by_role_and_label(Role::Slider, "Brightness");
    assert!(button.rect().min.y >= brightness.rect().max.y);
    let header = harness.get_by_role_and_label(Role::Button, "Tonal ranges, options");
    assert!(
        header.rect().y_range().contains(button.rect().center().y),
        "{:?} on {:?}",
        button.rect(),
        header.rect()
    );
    header.click();
    harness.run();
    assert!(
        harness
            .state()
            .shell
            .group_open(COLOUR_BALANCE, TONAL_RANGES)
    );
    assert_eq!(picker_commands(&mut harness), []);
}
