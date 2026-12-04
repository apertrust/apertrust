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

//! The photo under a finger in Touch mode, through the app's frame (decision 94;
//! `docs/gui.md`, Touch mode's gestures; `docs/pickers.md`, On the photo): a picker's
//! words on the viewer bar, and a long press with a picker on, which resets its area.

use apertrust_engine::picker::DEFAULT_AREA;
use apertrust_engine::session::PickerReading;
use apertrust_ui::Mode;
use apertrust_ui::testing::{long_press, touch};
use egui::TouchPhase;

use super::*;

/// The bench in `mode`, wide enough for a picker's words on the viewer bar, its frames
/// close enough for two taps to make a double-tap ([`quick_bench`]).
fn bench_in_mode(mode: Mode) -> Harness<'static, Bench> {
    let settings = Settings {
        mode,
        ..Settings::default()
    };
    quick_bench(OperatingSystem::Nix, &settings, egui::vec2(2000.0, 800.0))
}

/// Whether the viewer bar shows `words`.
fn bar_says(harness: &Harness<'_, Bench>, words: &str) -> bool {
    harness
        .query_by_role_and_label(Role::Label, words)
        .is_some()
}

/// The viewer bar says how to use White balance's area picker in a finger's words in
/// Touch mode, tap, long-press and Done (decision 105), and in a pointer's otherwise.
#[test]
fn the_viewer_bar_says_a_picker_s_words_for_the_mode() {
    let touch = "Tap for a small area, or drag one. Drag a corner to resize. Long-press resets \
                 the area. Done ends.";
    let standard = "Click for a small area, or drag one. Drag a corner to resize. Right-click \
                    resets the area. Esc ends.";
    for (mode, said, not) in [
        (Mode::Touch, touch, standard),
        (Mode::Standard, standard, touch),
    ] {
        let mut harness = bench_in_mode(mode);
        harness.state().open_sized([6000, 4000]);
        harness.run();
        spot_on(&mut harness);
        assert!(bar_says(&harness, said), "{mode:?}");
        assert!(!bar_says(&harness, not), "{mode:?}");
    }
}

/// The bench in Touch mode with a live photo 6000 × 4000 pixels and its frame, and White
/// balance's picker on at its default area, read.
fn picking() -> Harness<'static, Bench> {
    let mut harness = bench_in_mode(Mode::Touch);
    harness.state().open_sized([6000, 4000]);
    harness.state().frame_shown([6000, 4000]);
    harness.run();
    spot_on(&mut harness);
    let through = harness.state().record.count();
    let reading = PickerReading {
        through,
        picker: SPOT_PICKER,
        region: DEFAULT_AREA,
        tool: None,
        frame: None,
    };
    let reading = Some(reading);
    harness.state().queue(Event::Picker { through, reading });
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The picker commands sent since the last look.
fn picker_commands(harness: &mut Harness<'_, Bench>) -> Vec<PickerCommand> {
    let commands = harness.state_mut().take_commands();
    (commands.into_iter())
        .filter_map(|command| match command {
            Command::Picker(command) => Some(command),
            _ => None,
        })
        .collect()
}

/// The picker's node on the photo, the photo area that takes its presses.
fn picker_area(harness: &Harness<'_, Bench>) -> egui::Rect {
    let node = harness.get_by(|node| node.role() == Role::Group && node.value().is_some());
    node.rect()
}

/// With a picker on, a long press on the photo is the picker's, as a right-click is
/// (decisions 94 and 105): the click's area the press made is reset as it is held, the
/// lift sends nothing more, and the photo's menu does not open.
#[test]
fn a_long_press_with_a_picker_on_resets_its_area_and_opens_no_menu() {
    let mut harness = picking();
    let at = picker_area(&harness).center();
    long_press(&mut harness, at);
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
    let sent = picker_commands(&mut harness);
    assert!(
        matches!(
            sent.as_slice(),
            [
                PickerCommand::Area { done: false, .. },
                PickerCommand::Reset
            ]
        ),
        "{sent:?}"
    );
    assert!(!menu_open(&harness, "Photo"));
    assert!(harness.query_by_role(Role::Menu).is_none());
}
