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
    ButtonIcon, ChoiceStyle, ComputeEnd, DefinitionError, End, Face, Group, GroupKind, LineStart,
    OpensIn, OperationReadout, ProcessingDefinition, Row, Slider, ViewEnd,
};
use crate::testing::definition::{
    CONTRAST, action, group, group_ending, line, page, page_ending, with_mode,
};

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

/// A wand: a compute at a group's header, built over the tool's readout.
const WAND: End = End::Compute(ComputeEnd {
    id: "fit",
    face: Face::Icon(ButtonIcon::Straighten),
    unported: false,
});

/// A page ending with `group`, whose tool declares the readout a built compute works from.
fn reading(group: Row) -> ProcessingDefinition {
    ProcessingDefinition {
        readouts: &[OperationReadout {
            id: "mask_histogram",
            operation: "toneequal",
            output: None,
        }],
        ..page_ending(&[group])
    }
}

/// A group's end items are the header's buttons, declared as a line's are: a compute among
/// the tool's computes, its action among the tool's own actions and its words.
#[test]
fn a_group_s_compute_end_counts_among_the_tool_s_computes() {
    for kind in [GroupKind::Collapsible, GroupKind::Options] {
        let wand = group_ending("fit", kind, CONTRAST, &[WAND]);
        assert_eq!(wand.end(), [WAND], "{kind:?}");
        let definition = reading(wand);
        assert_eq!(definition.check(), Ok(()), "{kind:?}");
        assert_eq!(
            definition.computes().collect::<Vec<_>>(),
            ["fit"],
            "{kind:?}"
        );
        assert_eq!(definition.own_actions(), [("fit", false)], "{kind:?}");
        assert_eq!(definition.action_ids(), [("fit", false)], "{kind:?}");
        // Its words are an action's, `tool-<tool>-action-<id>-…`, from which the app's
        // registry makes `tool-<tool>-<id>`.
        let words = crate::messages::of(&definition);
        for id in [
            "tool-page-action-fit-label",
            "tool-page-action-fit-full",
            "tool-page-action-fit-promise",
        ] {
            assert!(words.iter().any(|w| w == id), "{kind:?}: {id}: {words:?}");
        }
    }
}

/// A slider's compute end is one of the tool's computes and own actions, as a group's.
#[test]
fn a_slider_s_compute_end_counts_among_the_tool_s_computes() {
    let End::Compute(compute) = WAND else {
        unreachable!()
    };
    let wand = End::Compute(ComputeEnd {
        id: "fit_contrast",
        ..compute
    });
    let slider = Row::Slider(Slider::new("contrast").end(wand));
    let definition = reading(slider);
    assert_eq!(definition.check(), Ok(()));
    assert_eq!(definition.computes().collect::<Vec<_>>(), ["fit_contrast"]);
    assert_eq!(definition.own_actions(), [("fit_contrast", false)]);
}

/// A compute end on a row that draws none, a choice's, is refused by the check, so the
/// tool's computes never list one.
#[test]
fn a_choice_s_compute_end_is_refused_so_no_compute_lists_it() {
    const WANDS: &[End] = &[WAND];
    let choice = Row::Choice {
        control: "mode",
        style: ChoiceStyle::List,
        end: WANDS,
    };
    let definition = reading(choice);
    assert_eq!(
        definition.check(),
        Err(DefinitionError::EndNotDrawn("mode"))
    );
}

/// A compute not ported is an action too, and is no compute the session runs.
#[test]
fn a_group_s_unported_compute_is_an_action_the_session_does_not_run() {
    let End::Compute(compute) = WAND else {
        unreachable!()
    };
    let wand = End::Compute(ComputeEnd {
        unported: true,
        ..compute
    });
    let definition = page_ending(&[group_ending("fit", GroupKind::Options, CONTRAST, &[wand])]);
    assert_eq!(definition.check(), Ok(()));
    assert_eq!(definition.computes().count(), 0);
    assert_eq!(definition.own_actions(), [("fit", true)]);
}

/// A group's view is a view of the tool's, found as a line's is.
#[test]
fn a_group_s_view_end_is_one_of_the_tool_s_views() {
    let eye = End::View(ViewEnd {
        id: "zones",
        operation: "toneequal",
    });
    let definition = page_ending(&[group_ending(
        "fit",
        GroupKind::Collapsible,
        CONTRAST,
        &[eye],
    )]);
    assert_eq!(definition.check(), Ok(()));
    assert_eq!(definition.views_shown().count(), 1);
    assert!(definition.view_shown("zones").is_some());
}

/// A group with no ends, as every group is declared with `..Group::NONE`, adds nothing.
#[test]
fn a_group_with_no_ends_adds_none() {
    let plain = group("tuning", GroupKind::Collapsible, CONTRAST);
    assert!(plain.end().is_empty());
    assert!(Group::NONE.ends.is_empty());
    let definition = page_ending(&[plain]);
    assert_eq!(definition.computes().count(), 0);
    assert!(definition.own_actions().is_empty());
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

/// Rows following a view hold their rows and show no control of their own, as every row
/// that follows a value does; the rows inside show theirs.
#[test]
fn rows_following_a_view_hold_their_rows() {
    static INSIDE: [Row; 2] = [
        Row::Slider(Slider::new("contrast")),
        Row::Line {
            start: LineStart::None,
            readouts: &[],
            end: &[End::Picker("level")],
        },
    ];
    for view in [OpensIn::Sliders, OpensIn::Second] {
        let when = Row::WhenView {
            view,
            rows: &INSIDE,
        };
        assert!(when.controls().is_empty());
        assert!(when.end().is_empty());
        assert_eq!(when.rows().len(), 2);
        assert!(std::ptr::eq(when.rows(), &INSIDE[..]));
    }
}
