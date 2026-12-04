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
    ButtonIcon, CursorDef, CursorGroup, DefinitionError, End, Gesture, LineStart, ModeEnd, Picker,
    PickerKind, ProcessingDefinition, Row, Slider, Surface, ToolCursor, ToolDefinition,
};
use crate::testing::definition::{CHART, LEVEL, page, with_mode};

/// A picker cursor for [`LEVEL`], an area picker that writes controls.
const LEVEL_CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: "level",
        group: CursorGroup::Pick,
        icon: "pick",
        key: Some("L"),
        order: 100,
        gestures: &[],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    picker: Some("level"),
};

/// [`PAGE`] with `cursors`, [`LEVEL`] on contrast's quad, and a point picker, `dot`,
/// and one that only shows, `shown`, in a line of pickers.
fn with_cursors(cursors: &[ToolCursor]) -> Result<(), DefinitionError> {
    const DOT: Picker = Picker {
        id: "dot",
        kind: PickerKind::Point,
        ..LEVEL
    };
    const SHOWN: Picker = Picker {
        id: "shown",
        writes: &[],
        ..LEVEL
    };
    let rows = [
        Row::Setting(CHART),
        Row::Slider(Slider::new("contrast").end(End::Picker("level"))),
        Row::Line {
            start: LineStart::None,
            readout: None,
            end: &[End::Picker("dot"), End::Picker("shown")],
        },
    ];
    let page = page(with_mode(&rows));
    ProcessingDefinition {
        tool: ToolDefinition {
            toolbar: &[],
            cursors: Box::leak(cursors.into()),
            ..page.tool
        },
        pickers: &[LEVEL, DOT, SHOWN],
        ..page
    }
    .check()
}

/// A tool's cursor turns one of its pickers on, one that writes no control among them,
/// one cursor a picker, in Pick, on the Viewer alone, with no gestures, which its
/// picker's kinds decide, and no amounts (`docs/cursors.md`, The API).
#[test]
fn a_tool_s_cursor_turns_one_of_its_pickers_on() {
    let dot = ToolCursor {
        cursor: CursorDef {
            id: "dot",
            key: None,
            ..LEVEL_CURSOR.cursor
        },
        picker: Some("dot"),
    };
    let shown = ToolCursor {
        cursor: CursorDef {
            id: "shown",
            ..dot.cursor
        },
        picker: Some("shown"),
    };
    assert_eq!(with_cursors(&[]), Ok(()));
    assert_eq!(with_cursors(&[LEVEL_CURSOR, dot, shown]), Ok(()));
    let with = |change: fn(&mut CursorDef)| {
        let mut cursor = LEVEL_CURSOR;
        change(&mut cursor.cursor);
        cursor
    };
    let naming = |picker| ToolCursor {
        picker,
        ..LEVEL_CURSOR
    };
    let refused: Vec<(&str, Vec<ToolCursor>, DefinitionError)> = vec![
        (
            "no snake_case id",
            vec![with(|c| c.id = "Level")],
            DefinitionError::Id("Level"),
        ),
        (
            "an id twice",
            vec![
                LEVEL_CURSOR,
                ToolCursor {
                    cursor: CursorDef {
                        id: "level",
                        ..dot.cursor
                    },
                    ..dot
                },
            ],
            DefinitionError::DuplicateCursor("level"),
        ),
        (
            "a picker the tool lacks",
            vec![naming(Some("spot"))],
            DefinitionError::CursorPicker("level"),
        ),
        (
            "two cursors for one picker",
            vec![LEVEL_CURSOR, with(|c| c.id = "again")],
            DefinitionError::CursorsOfPicker("level"),
        ),
        (
            "a group other than Pick",
            vec![with(|c| c.group = CursorGroup::Mask)],
            DefinitionError::CursorGroup("level"),
        ),
        (
            "gestures",
            vec![with(|c| c.gestures = &[Gesture::Click, Gesture::Area])],
            DefinitionError::CursorGestures("level"),
        ),
        (
            "no surface",
            vec![with(|c| c.surfaces = &[])],
            DefinitionError::CursorSurfaces("level"),
        ),
        (
            "the Browser too",
            vec![with(|c| c.surfaces = &[Surface::Viewer, Surface::Browser])],
            DefinitionError::CursorSurfaces("level"),
        ),
        (
            "amounts",
            vec![with(|c| c.options = &[Row::Setting(CHART)])],
            DefinitionError::CursorOptions("level"),
        ),
    ];
    for (case, cursors, error) in refused {
        assert_eq!(with_cursors(&cursors), Err(error), "{case}");
    }
}

/// A mode cursor for a `line` mode: in Geometry, a drag whose direction counts.
const LINE_CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: "line",
        group: CursorGroup::Geometry,
        icon: "straighten",
        key: None,
        order: 100,
        gestures: &[Gesture::Shape],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    picker: None,
};

/// [`PAGE`] with `cursors` and contrast's end item a `line` mode, `built` or not.
fn with_mode_end(cursors: &[ToolCursor], built: bool) -> Result<(), DefinitionError> {
    let end = End::Mode(ModeEnd {
        id: "line",
        icon: ButtonIcon::Straighten,
        unported: !built,
    });
    let rows = [Row::Slider(Slider::new("contrast").end(end))];
    let page = page(with_mode(&rows));
    ProcessingDefinition {
        tool: ToolDefinition {
            toolbar: &[],
            cursors: Box::leak(cursors.into()),
            ..page.tool
        },
        pickers: &[],
        ..page
    }
    .check()
}

/// A mode's cursor is chosen by the built mode of its id, its second door, in Geometry,
/// with its own gestures, on the Viewer alone and with no amounts (decision 107); a mode
/// is built exactly where its cursor is.
#[test]
fn a_mode_s_cursor_is_chosen_by_its_built_mode() {
    assert_eq!(with_mode_end(&[], false), Ok(()));
    assert_eq!(with_mode_end(&[LINE_CURSOR], true), Ok(()));
    let with = |change: fn(&mut CursorDef)| {
        let mut cursor = LINE_CURSOR;
        change(&mut cursor.cursor);
        cursor
    };
    let refused: Vec<(&str, Vec<ToolCursor>, bool, DefinitionError)> = vec![
        (
            "a mode built with no cursor",
            vec![],
            true,
            DefinitionError::EndNotBuilt("line"),
        ),
        (
            "a cursor for a mode not built",
            vec![LINE_CURSOR],
            false,
            DefinitionError::CursorMode("line"),
        ),
        (
            "a cursor with no mode",
            vec![with(|c| c.id = "other")],
            true,
            DefinitionError::EndNotBuilt("line"),
        ),
        (
            "a group other than Geometry",
            vec![with(|c| c.group = CursorGroup::Pick)],
            true,
            DefinitionError::CursorGroup("line"),
        ),
        (
            "no gestures",
            vec![with(|c| c.gestures = &[])],
            true,
            DefinitionError::CursorGestures("line"),
        ),
        (
            "the Browser too",
            vec![with(|c| c.surfaces = &[Surface::Viewer, Surface::Browser])],
            true,
            DefinitionError::CursorSurfaces("line"),
        ),
        (
            "amounts",
            vec![with(|c| c.options = &[Row::Setting(CHART)])],
            true,
            DefinitionError::CursorOptions("line"),
        ),
    ];
    for (case, cursors, built, error) in refused {
        assert_eq!(with_mode_end(&cursors, built), Err(error), "{case}");
    }
    // A cursor of another id and no mode naming it.
    let alone = with(|c| c.id = "other");
    let rows = [Row::Slider(Slider::new("contrast"))];
    let page = page(with_mode(&rows));
    let definition = ProcessingDefinition {
        tool: ToolDefinition {
            toolbar: &[],
            cursors: Box::leak(vec![alone].into_boxed_slice()),
            ..page.tool
        },
        pickers: &[],
        ..page
    };
    assert_eq!(
        definition.check(),
        Err(DefinitionError::CursorMode("other"))
    );
}
