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

use super::*;
use crate::testing::definition::{CONTRAST, PAGE, PAGE_CONTROLS, group, page_ending};
use crate::{ChoiceStyle, Control, ControlKind, ToolDefinition};

/// `definition` with `main` its main controls.
fn with_main(
    definition: ProcessingDefinition,
    main: &'static [&'static str],
) -> ProcessingDefinition {
    ProcessingDefinition {
        tool: ToolDefinition {
            main_controls: main,
            ..definition.tool
        },
        ..definition
    }
}

/// Each main control names a row of the page: a control a row shows, a group, a widget;
/// one no row shows is refused.
#[test]
fn a_main_control_is_one_of_the_page_s_rows() {
    let page = || ProcessingDefinition { ..PAGE };
    assert_eq!(
        with_main(page(), &["amount", "fine_tuning"]).check(),
        Ok(())
    );
    assert_eq!(
        with_main(page(), &["amount", "exposure"]).check(),
        Err(DefinitionError::MainControlUnknown("exposure"))
    );
}

/// An options group is never a main control (rule 8), nor a row only inside one, which
/// never shows first; a feature group is, and so is a row inside it.
#[test]
fn an_options_group_is_never_a_main_control() {
    let ending = |kind| page_ending(&[group("details", kind, CONTRAST)]);
    for main in [&["details"], &["contrast"]] {
        let collapsible = with_main(ending(GroupKind::Collapsible), main);
        assert_eq!(collapsible.check(), Ok(()));
        assert_eq!(
            with_main(ending(GroupKind::Options), main).check(),
            Err(DefinitionError::MainControlOptions(main[0]))
        );
    }
}

/// A tool with a Method row lists it among its main controls (rule 7), unless it lists
/// none, shown whole.
#[test]
fn a_method_row_is_always_a_main_control() {
    let method = Control {
        id: METHOD,
        kind: ControlKind::Choice {
            options: &["fast", "fine"],
            default: 0,
            unported: &[],
        },
        unit: None,
        unported: false,
    };
    let controls = Box::leak([PAGE_CONTROLS, &[method]].concat().into_boxed_slice());
    let mut definition = ProcessingDefinition { controls, ..PAGE };
    definition.tool.before = Box::leak(Box::new([
        Row::Choice {
            control: METHOD,
            style: ChoiceStyle::Segmented,
            end: &[],
        },
        Row::slider("amount"),
    ]));
    let with = |main| with_main(ProcessingDefinition { ..definition }, main);
    assert_eq!(with(&[]).check(), Ok(()));
    assert_eq!(with(&["method", "amount"]).check(), Ok(()));
    assert_eq!(
        with(&["amount"]).check(),
        Err(DefinitionError::MainControlsMethod)
    );
}
