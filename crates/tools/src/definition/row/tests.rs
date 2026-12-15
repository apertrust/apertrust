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

use crate::definition::{
    ButtonIcon, DefinitionError, End, Face, Group, GroupKind, LineStart, Row, Slider,
};
use crate::testing::definition::{CONTRAST, action, group, line, page, page_ending, with_mode};

#[test]
fn a_group_holds_its_rows_whatever_its_kind() {
    for kind in [GroupKind::Plain, GroupKind::Collapsible, GroupKind::Options] {
        let held = group("tuning", kind, CONTRAST);
        assert_eq!(held.rows().len(), 1, "{kind:?}");
        assert!(held.controls().is_empty(), "{kind:?}");
        let definition = page_ending(std::slice::from_ref(&held));
        assert_eq!(definition.check(), Ok(()), "{kind:?}");
        // Its rows are listed after it, the control shown once, inside it.
        let rows: Vec<&Row> = definition.rows().collect();
        let at = rows
            .iter()
            .position(|row| matches!(row, Row::Group(Group { id: "tuning", .. })))
            .unwrap();
        assert_eq!(rows[at + 1].controls(), ["contrast"], "{kind:?}");
    }
}

#[test]
fn a_collapsible_group_inside_another_is_refused() {
    // At any depth, as inside a mode's rows, and inside a plain group too.
    let inner = group("inner", GroupKind::Collapsible, CONTRAST);
    let mode = Row::When {
        control: "mode",
        is: &["bilateral"],
        rows: Box::leak(Box::new([inner.clone()])),
    };
    for kind in [GroupKind::Collapsible, GroupKind::Plain] {
        let outer = group("outer", kind, std::slice::from_ref(&mode));
        assert_eq!(
            page(with_mode(&[outer])).check(),
            Err(DefinitionError::GroupInGroup("inner")),
            "{kind:?}"
        );
    }
}

#[test]
fn an_options_group_inside_another_group_is_refused() {
    // As a collapsible one is, whatever the outer kind, and at any depth.
    let inner = group("inner", GroupKind::Options, CONTRAST);
    let mode = Row::When {
        control: "mode",
        is: &["bilateral"],
        rows: Box::leak(Box::new([inner.clone()])),
    };
    for kind in [GroupKind::Plain, GroupKind::Collapsible, GroupKind::Options] {
        for rows in [std::slice::from_ref(&inner), std::slice::from_ref(&mode)] {
            let outer = group("outer", kind, rows);
            assert_eq!(
                page_ending(&[outer]).check(),
                Err(DefinitionError::GroupInGroup("inner")),
                "{kind:?}"
            );
        }
    }
}

#[test]
fn a_collapsible_group_inside_an_options_group_is_refused() {
    let inner = group("inner", GroupKind::Collapsible, CONTRAST);
    let outer = group("outer", GroupKind::Options, &[inner]);
    assert_eq!(
        page_ending(&[outer]).check(),
        Err(DefinitionError::GroupInGroup("inner"))
    );
}

#[test]
fn a_plain_group_inside_an_options_group_is_allowed() {
    let plain = group("target", GroupKind::Plain, CONTRAST);
    let outer = group("details", GroupKind::Options, &[plain]);
    assert_eq!(page_ending(&[outer]).check(), Ok(()));
}

#[test]
fn a_plain_group_inside_a_collapsible_one_is_allowed() {
    // As Colour calibration's Target in its area colour mapping.
    let plain = group("target", GroupKind::Plain, CONTRAST);
    let outer = group(
        "mapping",
        GroupKind::Collapsible,
        std::slice::from_ref(&plain),
    );
    assert_eq!(page(with_mode(&[outer])).check(), Ok(()));
    // Two plain groups never nest.
    let outer = group("mapping", GroupKind::Plain, &[plain]);
    assert_eq!(
        page(with_mode(&[outer])).check(),
        Err(DefinitionError::GroupInGroup("target"))
    );
}

#[test]
fn an_empty_plain_group_is_refused() {
    // A collapsible one with no rows has nothing behind it yet; a plain one is only its
    // rows' title.
    let rows = [
        Row::Slider(Slider::new("contrast")),
        group("empty", GroupKind::Plain, &[]),
    ];
    assert_eq!(
        page(with_mode(&rows)).check(),
        Err(DefinitionError::EmptyGroup("empty"))
    );
}

/// What each shape of row shows: a line its control at its start and its pickers, a
/// slider its control and its end's picker.
#[test]
fn a_line_shows_its_start_s_control_and_its_pickers() {
    let icon = Face::Icon(ButtonIcon::RotateLeft);
    let buttons = line(
        LineStart::Control("orientation"),
        None,
        &[action("rotate", icon, false), action("flip", icon, false)],
    );
    assert_eq!(buttons.controls(), ["orientation"]);
    assert!(buttons.pickers().next().is_none());
    let pickers = line(
        LineStart::Label("auto_tune"),
        None,
        &[End::Picker("black"), End::Picker("white")],
    );
    assert!(pickers.controls().is_empty());
    assert!(pickers.pickers().eq(["black", "white"]));
    let text = line(LineStart::None, None, &[action("auto", Face::Text, true)]);
    assert!(text.controls().is_empty() && text.pickers().next().is_none());
    let slider = Row::Slider(Slider::new("contrast").end(End::Picker("level")));
    assert_eq!(slider.controls(), ["contrast"]);
    assert!(slider.pickers().eq(["level"]));
    let plain = Row::Slider(Slider::new("contrast"));
    assert!(plain.pickers().next().is_none());
}
