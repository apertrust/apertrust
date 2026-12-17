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

//! The fixtures the tests of a tool's definition share.

use crate::definition::{
    ActionEnd, ButtonIcon, ChoiceStyle, Control, ControlKind, Coordinate, End, Face, Group,
    GroupKind, LineStart, Lives, Picker, PickerKind, ProcessingDefinition, ReadoutDef, Reset, Row,
    SettingRow, Slider, Space, Tab, ToolDefinition, Track, Unit, Widget,
};

/// A line of one text action not ported, `id`, as AgX's Read exposure.
macro_rules! action_line {
    ($id:expr) => {
        Row::Line {
            start: LineStart::None,
            readouts: &[],
            end: &[End::Action(ActionEnd {
                id: $id,
                face: Face::Text,
                menu: &[],
                reads: &[],
                unported: true,
            })],
        }
    };
}
pub(crate) use action_line;

/// An icon action that runs, `id`, as Orientation's buttons.
pub(crate) const fn button(id: &'static str) -> End {
    End::Action(ActionEnd {
        id,
        face: Face::Icon(ButtonIcon::RotateLeft),
        menu: &[],
        reads: &[],
        unported: false,
    })
}

pub(crate) static CONTROLS: &[Control] = &[
    Control::number("exposure", (-3.0, 4.0), 0.01, 0.0, Some(Unit::Ev)),
    Control {
        id: "mode",
        kind: ControlKind::Choice {
            options: &["soft", "hard"],
            default: 0,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control::flag("preserve", true),
    Control {
        id: "curve",
        kind: ControlKind::Points {
            default: &[[0.0, 0.0], [1.0, 1.0]],
        },
        unit: None,
        unported: false,
    },
];

pub(crate) static ROWS: &[Row] = &[
    Row::Slider(Slider::new("exposure")),
    Row::Group(Group {
        id: "look",
        kind: GroupKind::Plain,
        rows: &[
            Row::Choice {
                control: "mode",
                style: ChoiceStyle::Segmented,
                end: &[],
            },
            Row::Toggle {
                control: "preserve",
                end: &[],
            },
            Row::Custom {
                widget: Widget::Curve,
                controls: &["curve"],
            },
        ],
        ..Group::NONE
    }),
];

pub(crate) static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "look",
        tabs: &[Tab {
            id: None,
            rows: ROWS,
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        toolbar: &[],
        cursors: &[],
        shortcuts: &[],
        lives: Lives::ToolsPanel,
    },
    version: 1,
    layers: true,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

/// A number from 0 to 1, at 0.
const fn number(id: &'static str) -> Control {
    Control::number(id, (0.0, 1.0), 0.01, 0.0, None)
}

/// A page as darktable draws one, as local contrast and demosaic do: a mode whose
/// third option is not ported, a parameter under another label in each mode, a
/// collapsible group with rows shown while a toggle is on, and rows before and after
/// every tab's.
pub(crate) static PAGE_CONTROLS: &[Control] = &[
    number("amount"),
    Control {
        id: "mode",
        kind: ControlKind::Choice {
            options: &["bilateral", "laplacian", "neural"],
            default: 0,
            unported: &["neural"],
        },
        unit: None,
        unported: false,
    },
    number("detail"),
    number("contrast"),
    Control::flag("smooth", false),
    number("radius"),
    Control::flag("mask", false),
];

pub(crate) const MODE: Row = Row::Choice {
    control: "mode",
    style: ChoiceStyle::List,
    end: &[],
};

/// `contrast`'s row, and its row under its other label.
pub(crate) const CONTRAST: &[Row] = &[Row::Slider(Slider::new("contrast"))];
pub(crate) const HIGHLIGHTS: &[Row] = &[Row::Slider(Slider::new("contrast").label("highlights"))];

pub(crate) const FINE_TUNING: Row = Row::Group(Group {
    id: "fine_tuning",
    kind: GroupKind::Collapsible,
    rows: &[
        Row::Toggle {
            control: "smooth",
            end: &[],
        },
        Row::When {
            control: "smooth",
            is: &["true"],
            rows: &[Row::Slider(Slider::new("radius"))],
        },
    ],
    ..Group::NONE
});

static PAGE_TABS: &[Tab] = &[
    Tab {
        id: Some("main"),
        rows: &[
            MODE,
            Row::Slider(Slider::new("detail")),
            Row::When {
                control: "mode",
                is: &["bilateral"],
                rows: CONTRAST,
            },
            Row::When {
                control: "mode",
                is: &["laplacian", "neural"],
                rows: HIGHLIGHTS,
            },
        ],
    },
    Tab {
        id: Some("fine"),
        rows: &[FINE_TUNING],
    },
];

pub(crate) static PAGE: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "page",
        tabs: PAGE_TABS,
        before: &[Row::Slider(Slider::new("amount"))],
        after: &[Row::Toggle {
            control: "mask",
            end: &[],
        }],
        main_controls: &[],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        toolbar: &[],
        cursors: &[],
        shortcuts: &[],
        lives: Lives::ToolsPanel,
    },
    version: 1,
    layers: true,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: PAGE_CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

/// [`PAGE`] with its first tab's rows in place of its own.
pub(crate) fn page(rows: &'static [Row]) -> ProcessingDefinition {
    ProcessingDefinition {
        tool: ToolDefinition {
            tabs: Box::leak(Box::new([
                Tab {
                    id: Some("main"),
                    rows,
                },
                Tab {
                    id: Some("fine"),
                    rows: &[FINE_TUNING],
                },
            ])),
            ..PAGE.tool
        },
        ..PAGE
    }
}

/// [`page`] with its rows after the tabs moved into the first tab's, where `rows` follow
/// them, so a tab's page ends with `rows`, as the rows of options groups are checked.
pub(crate) fn page_ending(rows: &[Row]) -> ProcessingDefinition {
    let mask = Row::Toggle {
        control: "mask",
        end: &[],
    };
    let mut all = vec![MODE.clone(), Row::Slider(Slider::new("detail")), mask];
    all.extend(rows.iter().cloned());
    let mut definition = page(Box::leak(all.into_boxed_slice()));
    definition.tool.after = &[];
    definition
}

/// `rows` with the mode and the rows `contrast` needs around them.
pub(crate) fn with_mode(rows: &[Row]) -> &'static [Row] {
    let mut all = vec![MODE.clone(), Row::Slider(Slider::new("detail"))];
    all.extend(rows.iter().cloned());
    Box::leak(all.into_boxed_slice())
}

/// A group of `kind` called `id`, holding `rows`.
pub(crate) fn group(id: &'static str, kind: GroupKind, rows: &[Row]) -> Row {
    Row::Group(Group {
        id,
        kind,
        rows: Box::leak(rows.to_vec().into_boxed_slice()),
        ..Group::NONE
    })
}

/// A group of `kind` called `id`, holding `rows`, with `ends` at its header's end.
pub(crate) fn group_ending(id: &'static str, kind: GroupKind, rows: &[Row], ends: &[End]) -> Row {
    Row::Group(Group {
        id,
        kind,
        rows: Box::leak(rows.to_vec().into_boxed_slice()),
        ends: Box::leak(ends.to_vec().into_boxed_slice()),
    })
}

/// A tool's setting, darktable's chart for its colour checker.
pub(crate) const CHART: SettingRow = SettingRow {
    id: "chart",
    kind: ControlKind::Choice {
        options: &["classic", "passport"],
        default: 0,
        unported: &[],
    },
    decimals: 0,
    track: Track::Plain,
    key: None,
    words: None,
    end: &[],
};

/// A picker writing `contrast` and `detail` and reading the chart, as Exposure's
/// writes its exposure and black and reads its area mode and target.
pub(crate) const LEVEL: Picker = Picker {
    id: "level",
    operation: "bilat",
    kind: PickerKind::Area,
    denoise: false,
    output: false,
    space: Space::Operation,
    keep: false,
    writes: &["contrast", "detail"],
    settings: &["chart"],
    words_by: None,
    once: None,
    icon: None,
};

/// An action at a line's end: `id`, its face and whether it is ported.
pub(crate) fn action(id: &'static str, face: Face, unported: bool) -> End {
    End::Action(ActionEnd {
        id,
        face,
        menu: &[],
        reads: &[],
        unported,
    })
}

/// A line of `end` after `start`, with `readout`.
pub(crate) fn line(start: LineStart, readout: Option<ReadoutDef>, end: &[End]) -> Row {
    Row::Line {
        start,
        readouts: Box::leak(readout.into_iter().collect()),
        end: Box::leak(end.into()),
    }
}

/// A coordinate from −1 to 2.
pub(crate) const fn coordinate(id: &'static str) -> Coordinate {
    Coordinate {
        id,
        min: -1.0,
        max: 2.0,
        step: 0.01,
        unit: None,
    }
}
