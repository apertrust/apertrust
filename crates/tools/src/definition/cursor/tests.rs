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

use crate::ProcessingTool;
use crate::definition::{
    AdjustDef, CursorDef, CursorDoes, CursorGroup, DefinitionError, End, Face, Gesture, LineStart,
    Picker, PickerKind, ProcessingDefinition, Row, Slider, Surface, ToolCursor, ToolDefinition,
    WellEntry, WellItem,
};
use crate::testing::definition::{CHART, LEVEL, button, page, with_mode};
use crate::testing::{Follow, Following, NUDGE};

/// An icon action that runs, `turn`, as Orientation's buttons.
const TURN: End = button("turn");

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
    does: CursorDoes::Mode("level"),
    unported: false,
};

/// [`PAGE`] with `cursors`, [`LEVEL`] on contrast's quad, and a point picker, `dot`,
/// one that only shows, `shown`, a one-shot one, `once`, and an icon action, `turn`, in a
/// line of end items; and two Adjust photo modes, `tilt`, and `read`, which reads.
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
    const ONCE: Picker = Picker {
        id: "once",
        once: Some(Face::Text),
        icon: None,
        ..LEVEL
    };
    let rows = [
        Row::Setting(CHART),
        Row::Slider(Slider::new("contrast").end(End::Picker("level"))),
        Row::Line {
            start: LineStart::None,
            readouts: &[],
            end: &[
                End::Picker("dot"),
                End::Picker("shown"),
                End::Picker("once"),
                TURN,
            ],
        },
    ];
    let page = page(with_mode(&rows));
    ProcessingDefinition {
        tool: ToolDefinition {
            header: &[],
            toolbar: &[],
            cursors: Box::leak(cursors.into()),
            ..page.tool
        },
        pickers: &[LEVEL, DOT, SHOWN, ONCE],
        adjust: &[
            AdjustDef {
                id: "tilt",
                operation: "exposure",
                view: None,
                gestures: &[],
                secondary: &[],
                guides: None,
                level_grid: false,
                reads: None,
                scroll: false,
            },
            AdjustDef {
                id: "read",
                operation: "exposure",
                view: None,
                gestures: &[Gesture::Click],
                secondary: &[],
                guides: None,
                level_grid: false,
                reads: Some("mask_at"),
                scroll: true,
            },
        ],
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
        does: CursorDoes::Mode("dot"),
        unported: false,
    };
    let shown = ToolCursor {
        cursor: CursorDef {
            id: "shown",
            ..dot.cursor
        },
        does: CursorDoes::Mode("shown"),
        unported: false,
    };
    assert_eq!(with_cursors(&[]), Ok(()));
    assert_eq!(with_cursors(&[LEVEL_CURSOR, dot, shown]), Ok(()));
    let with = |change: fn(&mut CursorDef)| {
        let mut cursor = LEVEL_CURSOR;
        change(&mut cursor.cursor);
        cursor
    };
    let naming = |picker| ToolCursor {
        does: CursorDoes::Mode(picker),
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
            vec![naming("spot")],
            DefinitionError::CursorPicker("level"),
        ),
        (
            "two cursors for one picker",
            vec![LEVEL_CURSOR, with(|c| c.id = "again")],
            DefinitionError::CursorsOfPicker("level"),
        ),
        (
            "a one-shot picker, never left on",
            vec![naming("once")],
            DefinitionError::Once("once"),
        ),
        (
            "a group other than Pick",
            vec![with(|c| c.group = CursorGroup::Mask)],
            DefinitionError::CursorGroup("level"),
        ),
        (
            "the Adjust photo modes' group",
            vec![with(|c| c.group = CursorGroup::Geometry)],
            DefinitionError::CursorGroup("level"),
        ),
        (
            "the Crop group",
            vec![with(|c| c.group = CursorGroup::Crop)],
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

/// A tool's cursor may turn on an Adjust photo mode too (decision 124), with the same
/// rules but for its group, Crop or Geometry.
#[test]
fn a_tool_s_cursor_turns_one_of_its_adjust_photo_modes_on() {
    let tilt = ToolCursor {
        cursor: CursorDef {
            id: "tilt",
            group: CursorGroup::Geometry,
            key: None,
            ..LEVEL_CURSOR.cursor
        },
        does: CursorDoes::Mode("tilt"),
        unported: false,
    };
    assert_eq!(with_cursors(&[LEVEL_CURSOR, tilt]), Ok(()));
    let framing = ToolCursor {
        cursor: CursorDef {
            group: CursorGroup::Crop,
            ..tilt.cursor
        },
        ..tilt
    };
    assert_eq!(with_cursors(&[LEVEL_CURSOR, framing]), Ok(()));
    for group in [CursorGroup::Pick, CursorGroup::Mask] {
        let elsewhere = ToolCursor {
            cursor: CursorDef {
                group,
                ..tilt.cursor
            },
            ..tilt
        };
        assert_eq!(
            with_cursors(&[elsewhere]),
            Err(DefinitionError::CursorGroup("tilt")),
            "{group:?}"
        );
    }
    let gestures = ToolCursor {
        cursor: CursorDef {
            gestures: &[Gesture::Area],
            ..tilt.cursor
        },
        ..tilt
    };
    assert_eq!(
        with_cursors(&[gestures]),
        Err(DefinitionError::CursorGestures("tilt"))
    );
    let twice = ToolCursor {
        cursor: CursorDef {
            id: "again",
            ..tilt.cursor
        },
        ..tilt
    };
    assert_eq!(
        with_cursors(&[tilt, twice]),
        Err(DefinitionError::CursorsOfPicker("tilt"))
    );
}

/// A cursor whose photo mode is not built yet is marked `unported` and names no photo mode
/// (decision 107), in Crop or Geometry like any other Adjust photo mode's; one marked so that
/// names a photo mode the tool has, or one not marked that names none, is refused.
#[test]
fn a_cursor_of_a_photo_mode_not_built_yet_names_none() {
    let later = ToolCursor {
        cursor: CursorDef {
            id: "later",
            group: CursorGroup::Geometry,
            key: None,
            ..LEVEL_CURSOR.cursor
        },
        does: CursorDoes::Mode("later"),
        unported: true,
    };
    assert_eq!(with_cursors(&[LEVEL_CURSOR, later]), Ok(()));
    let framing = ToolCursor {
        cursor: CursorDef {
            group: CursorGroup::Crop,
            ..later.cursor
        },
        ..later
    };
    assert_eq!(with_cursors(&[framing]), Ok(()));
    for group in [CursorGroup::Pick, CursorGroup::Mask] {
        let elsewhere = ToolCursor {
            cursor: CursorDef {
                group,
                ..later.cursor
            },
            ..later
        };
        assert_eq!(
            with_cursors(&[elsewhere]),
            Err(DefinitionError::CursorGroup("later")),
            "{group:?}"
        );
    }
    // Marked, but its photo mode is declared.
    let built = ToolCursor {
        does: CursorDoes::Mode("tilt"),
        ..later
    };
    assert_eq!(
        with_cursors(&[built]),
        Err(DefinitionError::CursorPicker("later"))
    );
    // Not marked, and its photo mode is not declared.
    let unmarked = ToolCursor {
        unported: false,
        ..later
    };
    assert_eq!(
        with_cursors(&[unmarked]),
        Err(DefinitionError::CursorPicker("later"))
    );
    // As any cursor, with one of its own and no gestures.
    let gestures = ToolCursor {
        cursor: CursorDef {
            gestures: &[Gesture::Area],
            ..later.cursor
        },
        ..later
    };
    assert_eq!(
        with_cursors(&[gestures]),
        Err(DefinitionError::CursorGestures("later"))
    );
    let twice = ToolCursor {
        cursor: CursorDef {
            id: "again",
            ..later.cursor
        },
        ..later
    };
    assert_eq!(
        with_cursors(&[later, twice]),
        Err(DefinitionError::CursorsOfPicker("later"))
    );
}

/// An Adjust photo mode that reads the photo under the pointer has its cursor beside the
/// pickers', in Pick alone (decision 139), with every other rule the same.
#[test]
fn a_reading_adjust_photo_mode_s_cursor_is_in_pick() {
    let read = ToolCursor {
        cursor: CursorDef {
            id: "read",
            key: None,
            ..LEVEL_CURSOR.cursor
        },
        does: CursorDoes::Mode("read"),
        unported: false,
    };
    assert_eq!(with_cursors(&[LEVEL_CURSOR, read]), Ok(()));
    for group in [CursorGroup::Crop, CursorGroup::Geometry, CursorGroup::Mask] {
        let elsewhere = ToolCursor {
            cursor: CursorDef {
                group,
                ..read.cursor
            },
            ..read
        };
        assert_eq!(
            with_cursors(&[elsewhere]),
            Err(DefinitionError::CursorGroup("read")),
            "{group:?}"
        );
    }
    let gestures = ToolCursor {
        cursor: CursorDef {
            gestures: &[Gesture::Click],
            ..read.cursor
        },
        ..read
    };
    assert_eq!(
        with_cursors(&[gestures]),
        Err(DefinitionError::CursorGestures("read"))
    );
}

/// A tool's cursor may run one of its actions on a click instead (decision 161), as
/// Orientation's turns do: in Crop or Geometry, with no gestures, which a click alone is,
/// one cursor an action; one naming an action the tool lacks, or marked not built, is
/// refused.
#[test]
fn a_tool_s_cursor_runs_one_of_its_actions() {
    let turn = ToolCursor {
        cursor: CursorDef {
            id: "turn",
            group: CursorGroup::Geometry,
            key: None,
            ..LEVEL_CURSOR.cursor
        },
        does: CursorDoes::Action("turn"),
        unported: false,
    };
    assert_eq!(with_cursors(&[LEVEL_CURSOR, turn]), Ok(()));
    let framing = ToolCursor {
        cursor: CursorDef {
            group: CursorGroup::Crop,
            ..turn.cursor
        },
        ..turn
    };
    assert_eq!(with_cursors(&[framing]), Ok(()));
    let with = |change: fn(&mut ToolCursor)| {
        let mut cursor = turn;
        change(&mut cursor);
        vec![cursor]
    };
    let refused: Vec<(&str, Vec<ToolCursor>, DefinitionError)> = vec![
        (
            "an action the tool lacks",
            with(|c| c.does = CursorDoes::Action("spin")),
            DefinitionError::CursorAction("turn"),
        ),
        (
            "a picker named as an action",
            with(|c| c.does = CursorDoes::Action("level")),
            DefinitionError::CursorAction("turn"),
        ),
        (
            "an action named as a photo mode",
            with(|c| c.does = CursorDoes::Mode("turn")),
            DefinitionError::CursorPicker("turn"),
        ),
        (
            "marked not built",
            with(|c| c.unported = true),
            DefinitionError::CursorAction("turn"),
        ),
        (
            "two cursors for one action",
            vec![
                turn,
                ToolCursor {
                    cursor: CursorDef {
                        id: "again",
                        ..turn.cursor
                    },
                    ..turn
                },
            ],
            DefinitionError::CursorsOfAction("turn"),
        ),
        (
            "Pick",
            with(|c| c.cursor.group = CursorGroup::Pick),
            DefinitionError::CursorGroup("turn"),
        ),
        (
            "Mask",
            with(|c| c.cursor.group = CursorGroup::Mask),
            DefinitionError::CursorGroup("turn"),
        ),
        (
            "gestures",
            with(|c| c.cursor.gestures = &[Gesture::Click]),
            DefinitionError::CursorGestures("turn"),
        ),
        (
            "the Browser too",
            with(|c| c.cursor.surfaces = &[Surface::Viewer, Surface::Browser]),
            DefinitionError::CursorSurfaces("turn"),
        ),
        (
            "amounts",
            with(|c| c.cursor.options = &[Row::Setting(CHART)]),
            DefinitionError::CursorOptions("turn"),
        ),
    ];
    for (case, cursors, error) in refused {
        assert_eq!(with_cursors(&cursors), Err(error), "{case}");
    }
}

/// The testing look tool's cursor in Crop, its Adjust photo mode `nudge`'s.
const NUDGE_CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: "nudge",
        group: CursorGroup::Crop,
        key: None,
        ..LEVEL_CURSOR.cursor
    },
    does: CursorDoes::Mode(NUDGE),
    unported: false,
};

/// The testing look tool's cursor in Geometry, one whose photo mode is not built yet.
const LATER_CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: "later",
        group: CursorGroup::Geometry,
        key: None,
        ..LEVEL_CURSOR.cursor
    },
    does: CursorDoes::Mode("later"),
    unported: true,
};

/// The testing look tool, which has the preset row `look` and, at its end, the action
/// `swap`, drawn with an icon of each of two states, then a line of an icon action,
/// `turn`, with a cursor in Crop and one in Geometry, and `well` as its well items.
fn with_well(well: &[WellItem]) -> Result<(), DefinitionError> {
    with_well_and(&[NUDGE_CURSOR, LATER_CURSOR], well)
}

/// [`with_well`] with `cursors` as the tool's cursors.
fn with_well_and(cursors: &[ToolCursor], well: &[WellItem]) -> Result<(), DefinitionError> {
    let base = Following(Follow::Look).definition();
    let turn = Row::Line {
        start: LineStart::None,
        readouts: &[],
        end: &[TURN],
    };
    let before: Vec<Row> = base.tool.before.iter().cloned().chain([turn]).collect();
    ProcessingDefinition {
        tool: ToolDefinition {
            before: Box::leak(before.into()),
            cursors: Box::leak(cursors.into()),
            well: Box::leak(well.into()),
            ..base.tool
        },
        ..*base
    }
    .check()
}

const fn item(group: CursorGroup, order: u32, entry: WellEntry) -> WellItem {
    WellItem {
        group,
        order,
        entry,
    }
}

/// A tool's preset row and its actions may be listed in Crop or Geometry, in any order,
/// each once (decision 161).
#[test]
fn a_tool_s_well_items_name_its_preset_rows_and_actions() {
    let swap = WellEntry::Action("swap");
    let look = WellEntry::Preset("look");
    assert_eq!(with_well(&[]), Ok(()));
    assert_eq!(
        with_well(&[
            item(CursorGroup::Crop, 100, swap),
            item(CursorGroup::Crop, 200, look),
        ]),
        Ok(())
    );
    assert_eq!(
        with_well(&[
            item(CursorGroup::Geometry, 100, swap),
            item(CursorGroup::Crop, 100, look),
        ]),
        Ok(())
    );
}

/// A well item is refused when it names a preset row or an action the tool lacks, the
/// same entry twice, in one group or two, or a group that takes no items.
#[test]
fn a_wrong_well_item_is_refused() {
    let swap = WellEntry::Action("swap");
    let look = WellEntry::Preset("look");
    let refused = [
        (
            "a preset row the tool lacks",
            vec![item(CursorGroup::Crop, 100, WellEntry::Preset("aspect"))],
            DefinitionError::UnknownWellPreset("aspect"),
        ),
        (
            "an action the tool lacks",
            vec![item(CursorGroup::Crop, 100, WellEntry::Action("flip"))],
            DefinitionError::UnknownWellAction("flip"),
        ),
        (
            "a preset row named as an action",
            vec![item(CursorGroup::Crop, 100, WellEntry::Action("look"))],
            DefinitionError::UnknownWellAction("look"),
        ),
        (
            "an action named as a preset row",
            vec![item(CursorGroup::Crop, 100, WellEntry::Preset("swap"))],
            DefinitionError::UnknownWellPreset("swap"),
        ),
        (
            "the same action twice",
            vec![
                item(CursorGroup::Crop, 100, swap),
                item(CursorGroup::Crop, 200, swap),
            ],
            DefinitionError::DuplicateWellItem("swap"),
        ),
        (
            "the same action in two groups",
            vec![
                item(CursorGroup::Crop, 100, swap),
                item(CursorGroup::Geometry, 100, swap),
            ],
            DefinitionError::DuplicateWellItem("swap"),
        ),
        (
            "the same preset row twice",
            vec![
                item(CursorGroup::Crop, 100, look),
                item(CursorGroup::Crop, 200, look),
            ],
            DefinitionError::DuplicateWellItem("look"),
        ),
        (
            "Pick, which takes no items",
            vec![item(CursorGroup::Pick, 100, swap)],
            DefinitionError::WellGroup("swap"),
        ),
        (
            "Select, which takes no items",
            vec![item(CursorGroup::Select, 100, look)],
            DefinitionError::WellGroup("look"),
        ),
        (
            "Mask, which takes no items",
            vec![item(CursorGroup::Mask, 100, swap)],
            DefinitionError::WellGroup("swap"),
        ),
        (
            "an action with one face, which runs from a cursor of its own",
            vec![item(CursorGroup::Geometry, 100, WellEntry::Action("turn"))],
            DefinitionError::WellActionFace("turn"),
        ),
    ];
    for (case, well, error) in refused {
        assert_eq!(with_well(&well), Err(error), "{case}");
    }
}

/// A well item is an option of its tool's cursor in its group (decision 161): one in a
/// group where the tool has no cursor is refused, whichever group and entry.
#[test]
fn a_well_item_in_a_group_with_no_cursor_of_its_tool_is_refused() {
    let swap = WellEntry::Action("swap");
    let look = WellEntry::Preset("look");
    for (cursors, group) in [
        (&[NUDGE_CURSOR][..], CursorGroup::Geometry),
        (&[LATER_CURSOR][..], CursorGroup::Crop),
        (&[][..], CursorGroup::Crop),
    ] {
        for entry in [swap, look] {
            let well = [item(group, 100, entry)];
            assert_eq!(
                with_well_and(cursors, &well),
                Err(DefinitionError::WellCursor(entry.name())),
                "{group:?} {entry:?}"
            );
            // With a cursor in the group, the same item holds.
            let both = [NUDGE_CURSOR, LATER_CURSOR];
            assert_eq!(with_well_and(&both, &well), Ok(()), "{group:?} {entry:?}");
        }
    }
}
