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

//! Levels' pickers under the graph as the board draws them (Simple tools · 10 · Levels):
//! Black, Grey and White each its word then its pipette, spread across the line, and Fit
//! to photo, its label, Fit to an area's picker and Whole photo's button.

use apertrust_engine::session::PhotoModeRef;
use apertrust_tools::pick::PickKeys;
use apertrust_ui::components::PickerAction;

use super::*;

/// The button named `name`, its box.
fn button(harness: &Harness<'static, Panel>, name: &str) -> Rect {
    harness.get_by_role_and_label(Role::Button, name).rect()
}

/// The label `text`, its box.
fn label(harness: &Harness<'static, Panel>, text: &str) -> Rect {
    harness.get_by_label(text).rect()
}

const BLACK: &str = "Pick black";
const GREY: &str = "Pick grey";
const WHITE: &str = "Pick white";
const AREA: &str = "Fit to an area";
const WHOLE: &str = "Fit to the whole photo";

/// Black, Grey and White are each a word then a pipette, the first word at the line's left
/// edge, the last pipette at its right, and Grey between them; Fit to photo's label is at
/// the line's left edge and its two buttons at its right, one line below, on every tab.
#[test]
fn the_pickers_sit_under_the_graph_spread_across_the_line_and_fit_to_photo_below() {
    let mut harness = levels_with(&[]);
    for tab in ["Luma", "Red", "Green", "Blue"] {
        if tab != "Luma" {
            harness.get_by_role_and_label(Role::Tab, tab).click();
            harness.run();
        }
        let graph = graph(&harness, &format!("Levels, {tab}"));
        let (black, grey, white) = (
            button(&harness, BLACK),
            button(&harness, GREY),
            button(&harness, WHITE),
        );
        let (area, whole) = (button(&harness, AREA), button(&harness, WHOLE));
        let words = ["Black", "Grey", "White"].map(|word| label(&harness, word));
        // Each word, then its pipette, on one line under the graph.
        for ((word, pipette), name) in words
            .iter()
            .zip([black, grey, white])
            .zip([BLACK, GREY, WHITE])
        {
            assert!(word.right() <= pipette.left() + 0.5, "{tab} {name}");
            assert!(
                (word.center().y - pipette.center().y).abs() < 2.0,
                "{tab} {name}"
            );
            assert!(pipette.top() >= graph.bottom() - 0.5, "{tab} {name}");
        }
        // The first word at the line's left edge, the last pipette at its right, the
        // middle pair between.
        let fit = label(&harness, "Fit to photo");
        assert!((words[0].left() - fit.left()).abs() < 1.0, "{tab}");
        assert!((white.right() - whole.right()).abs() < 1.0, "{tab}");
        assert!(
            black.right() < words[1].left() && grey.right() < words[2].left(),
            "{tab}"
        );
        assert!(
            words[1].left() > words[0].right() && words[2].left() > grey.right(),
            "{tab}"
        );
        // Fit to photo's line is below the pickers', its buttons at the line's right.
        assert!(fit.top() > white.bottom() - 0.5, "{tab}");
        assert!(
            area.right() < whole.left() && (whole.center().y - fit.center().y).abs() < 4.0,
            "{tab}"
        );
        // Spread: the gaps between the three are equal.
        let gaps = [
            words[1].left() - black.right(),
            words[2].left() - grey.right(),
        ];
        assert!((gaps[0] - gaps[1]).abs() < 2.0, "{tab}: {gaps:?}");
    }
}

/// A press on each of Black, Grey and White asks the session to turn that picker on as a
/// point, and on Fit to an area as its one kind; Whole photo reads once, never turning a
/// picker on.
#[test]
fn each_button_asks_for_its_picker() {
    let mut harness = levels_with(&[]);
    let on = |picker| Change::PhotoMode {
        tool: "levels",
        picker,
        action: PickerAction::On { area: false },
        keys: PickKeys::default(),
    };
    for (name, picker) in [
        (BLACK, "black"),
        (GREY, "grey"),
        (WHITE, "white"),
        (AREA, "fit_area"),
    ] {
        harness.state_mut().changes.clear();
        harness.get_by_role_and_label(Role::Button, name).click();
        harness.run();
        assert_eq!(harness.state().changes, [on(picker)], "{name}");
    }
    harness.state_mut().changes.clear();
    let whole = harness.get_by_role_and_label(Role::Button, WHOLE);
    assert_eq!(whole.accesskit_node().toggled(), None);
    whole.click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Once {
            tool: "levels",
            picker: "whole_photo",
            keys: PickKeys::default(),
        }]
    );
}

/// The picker on is lit as every picker's button is, and only that one.
#[test]
fn the_picker_on_is_lit() {
    for (picker, name) in [("grey", GREY), ("fit_area", AREA)] {
        let mut harness = levels_with(&[]);
        harness.state_mut().on = Some(PhotoModeRef::Tool {
            tool: "levels",
            mode: picker,
        });
        harness.run();
        for other in [BLACK, GREY, WHITE, AREA] {
            let toggled = harness
                .get_by_role_and_label(Role::Button, other)
                .accesskit_node()
                .toggled();
            assert_eq!(
                toggled == Some(egui::accesskit::Toggled::True),
                other == name,
                "{picker} on: {other} {toggled:?}"
            );
        }
    }
}
