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
use crate::values::ControlValue;

/// A line of one text action not ported, `id`, as AgX's Read exposure.
macro_rules! action_line {
    ($id:expr) => {
        Row::Line {
            start: LineStart::None,
            readout: None,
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

/// An icon action that runs, `id`, as Orientation's buttons.
const fn button(id: &'static str) -> End {
    End::Action(ActionEnd {
        id,
        face: Face::Icon(ButtonIcon::RotateLeft),
        menu: &[],
        reads: &[],
        unported: false,
    })
}

static CONTROLS: &[Control] = &[
    Control {
        id: "exposure",
        kind: ControlKind::Number {
            min: -3.0,
            max: 4.0,
            step: 0.01,
            default: 0.0,
        },
        unit: Some(Unit::Ev),
        unported: false,
    },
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
    Control {
        id: "preserve",
        kind: ControlKind::Bool { default: true },
        unit: None,
        unported: false,
    },
    Control {
        id: "curve",
        kind: ControlKind::Points { default: &[] },
        unit: None,
        unported: false,
    },
];

static ROWS: &[Row] = &[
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
    }),
];

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "look",
        tabs: &[Tab {
            id: None,
            rows: ROWS,
        }],
        before: &[],
        after: &[],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        toolbar: &[],
        cursors: &[],
        lives: Lives::ToolsPanel,
    },
    version: 1,
    layers: true,
    auto: false,
    switched: false,
    always_on: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    controls: CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

fn control(id: &str) -> &'static Control {
    DEFINITION.control(id).unwrap()
}

/// A number from 0 to 1, at 0.
const fn number(id: &'static str) -> Control {
    Control {
        id,
        kind: ControlKind::Number {
            min: 0.0,
            max: 1.0,
            step: 0.01,
            default: 0.0,
        },
        unit: None,
        unported: false,
    }
}

/// A page as darktable draws one, as local contrast and demosaic do: a mode whose
/// third option is not ported, a parameter under another label in each mode, a
/// collapsible group with rows shown while a toggle is on, and rows before and after
/// every tab's.
static PAGE_CONTROLS: &[Control] = &[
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
    Control {
        id: "smooth",
        kind: ControlKind::Bool { default: false },
        unit: None,
        unported: false,
    },
    number("radius"),
    Control {
        id: "mask",
        kind: ControlKind::Bool { default: false },
        unit: None,
        unported: false,
    },
];

const MODE: Row = Row::Choice {
    control: "mode",
    style: ChoiceStyle::List,
    end: &[],
};

/// `contrast`'s row, and its row under its other label.
const CONTRAST: &[Row] = &[Row::Slider(Slider::new("contrast"))];
const HIGHLIGHTS: &[Row] = &[Row::Slider(Slider::new("contrast").label("highlights"))];

static PER_MODE: &[Row] = &[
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
];

const FINE_TUNING: Row = Row::Group(Group {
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

static PAGE: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "page",
        tabs: PAGE_TABS,
        before: &[Row::Slider(Slider::new("amount"))],
        after: &[Row::Toggle {
            control: "mask",
            end: &[],
        }],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        toolbar: &[],
        cursors: &[],
        lives: Lives::ToolsPanel,
    },
    version: 1,
    layers: true,
    auto: false,
    switched: false,
    always_on: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    controls: PAGE_CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

/// [`PAGE`] with its first tab's rows in place of its own.
fn page(rows: &'static [Row]) -> ProcessingDefinition {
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

/// `rows` with the mode and the rows `contrast` needs around them.
fn with_mode(rows: &[Row]) -> &'static [Row] {
    let mut all = vec![MODE.clone(), Row::Slider(Slider::new("detail"))];
    all.extend(rows.iter().cloned());
    Box::leak(all.into_boxed_slice())
}

#[test]
fn a_definition_holds_together() {
    DEFINITION.check().unwrap();
    assert_eq!(
        DEFINITION.defaults().get("curve"),
        Some(&ControlValue::Points(Vec::new()))
    );
}

/// A utility's widget, drawn by its own body, is never a processing tool's row.
#[test]
fn a_processing_tool_shows_no_utility_s_widget() {
    for widget in [
        Widget::Scopes,
        Widget::History,
        Widget::CollectionsTopLine,
        Widget::CollectionsGroups,
        Widget::Styles,
        Widget::Info,
    ] {
        let rows = Box::leak(Box::new([Row::Custom {
            widget,
            controls: &[],
        }]));
        assert_eq!(page(rows).check(), Err(DefinitionError::Widget(widget)));
    }
}

#[test]
fn a_page_as_darktable_draws_it_holds_together() {
    PAGE.check().unwrap();
    // Before every tab's rows, the tabs', then after them, each row before those it
    // holds.
    let shown: Vec<Vec<&str>> = PAGE.rows().map(|row| row.controls().to_vec()).collect();
    assert_eq!(
        shown,
        [
            vec!["amount"],
            vec!["mode"],
            vec!["detail"],
            vec![],
            vec!["contrast"],
            vec![],
            vec!["contrast"],
            vec![],
            vec!["smooth"],
            vec![],
            vec!["radius"],
            vec!["mask"],
        ]
    );
    assert_eq!(page(with_mode(PER_MODE)).check(), Ok(()));
}

#[test]
fn a_control_in_two_rows_is_one_per_mode_never_two_at_once() {
    let twice = |rows: &[Row]| page(with_mode(rows)).check();
    let rows = |n| {
        Err(DefinitionError::Rows {
            control: "contrast",
            rows: n,
        })
    };
    let laplacian = Row::When {
        control: "mode",
        is: &["laplacian", "bilateral"],
        rows: HIGHLIGHTS,
    };
    // Both shown with the bilateral grid.
    assert_eq!(twice(&[PER_MODE[0].clone(), laplacian]), rows(2));
    // One shown in every mode.
    assert_eq!(
        twice(&[PER_MODE[0].clone(), Row::Slider(Slider::new("contrast"))]),
        rows(2)
    );
    // Apart on another control than the mode: shown together when both hold.
    let mask = Row::When {
        control: "mask",
        is: &["true"],
        rows: CONTRAST,
    };
    assert_eq!(twice(&[PER_MODE[0].clone(), mask]), rows(2));
    // Under every tab and in one.
    const UNDER: &[Row] = &[
        Row::Toggle {
            control: "mask",
            end: &[],
        },
        Row::Slider(Slider::new("detail")),
    ];
    let under = ProcessingDefinition {
        tool: ToolDefinition {
            after: UNDER,
            ..PAGE.tool
        },
        ..PAGE
    };
    assert_eq!(
        under.check(),
        Err(DefinitionError::Rows {
            control: "detail",
            rows: 2
        })
    );
}

#[test]
fn rows_follow_only_a_choice_or_a_toggle_for_values_it_holds() {
    let follow = |control, is| {
        let rows: &'static [Row] = Box::leak(Box::new([Row::When {
            control,
            is,
            rows: CONTRAST,
        }]));
        page(with_mode(rows)).check()
    };
    assert_eq!(
        follow("mode", &["neural"]),
        Ok(()),
        "an unported mode's rows"
    );
    for (control, is) in [
        ("missing", &["true"][..]),
        ("detail", &["0"]),
        ("mode", &["guided"]),
        ("mode", &[]),
        ("smooth", &["on"]),
    ] {
        assert_eq!(
            follow(control, is),
            Err(DefinitionError::Condition(control)),
            "{control} {is:?}"
        );
    }
    // Rows that hide the control they follow.
    const ITSELF: &[Row] = &[MODE, Row::Slider(Slider::new("contrast"))];
    let itself = Row::When {
        control: "mode",
        is: &["bilateral"],
        rows: ITSELF,
    };
    let rows: &'static [Row] = Box::leak(Box::new([Row::Slider(Slider::new("detail")), itself]));
    assert_eq!(page(rows).check(), Err(DefinitionError::Condition("mode")));
}

#[test]
fn rows_follow_a_control_on_another_tab_shown_outside_any_group_or_mode() {
    // Contrast on the Fine tab, following the Main tab's mode, as darktable's tone
    // equalizer's contrast compensation follows its filter.
    let two_tabs = |main: &'static [Row], fine: &'static [Row], after: &'static [Row]| {
        ProcessingDefinition {
            tool: ToolDefinition {
                tabs: Box::leak(Box::new([
                    Tab {
                        id: Some("main"),
                        rows: main,
                    },
                    Tab {
                        id: Some("fine"),
                        rows: fine,
                    },
                ])),
                after,
                ..PAGE.tool
            },
            ..PAGE
        }
        .check()
    };
    const FOLLOWING_MODE: &[Row] = &[
        FINE_TUNING,
        Row::When {
            control: "mode",
            is: &["bilateral"],
            rows: CONTRAST,
        },
    ];
    const MASK: &[Row] = &[Row::Toggle {
        control: "mask",
        end: &[],
    }];
    assert_eq!(two_tabs(with_mode(&[]), FOLLOWING_MODE, MASK), Ok(()));
    // The mask's toggle in a mode of the Main tab: rows on the Fine tab cannot follow
    // it, as it may be hidden there.
    let main = with_mode(&[
        Row::When {
            control: "mode",
            is: &["laplacian"],
            rows: MASK,
        },
        Row::When {
            control: "mode",
            is: &["bilateral"],
            rows: CONTRAST,
        },
    ]);
    const FOLLOWING_MASK: &[Row] = &[
        FINE_TUNING,
        Row::When {
            control: "mask",
            is: &["true"],
            rows: &[action_line!("masked")],
        },
    ];
    assert_eq!(
        two_tabs(main, FOLLOWING_MASK, &[]),
        Err(DefinitionError::Hidden("mask"))
    );
}

#[test]
fn rows_follow_a_control_only_where_one_of_its_rows_is_sure_to_show() {
    // The smooth toggle is in the Fine tab's group: rows on the Main tab, or in that
    // tab outside the group, would show while it is out of sight.
    assert_eq!(
        page(with_mode(&[Row::When {
            control: "smooth",
            is: &["true"],
            rows: CONTRAST,
        }]))
        .check(),
        Err(DefinitionError::Hidden("smooth"))
    );
    const OUTSIDE: &[Row] = &[
        FINE_TUNING,
        Row::When {
            control: "smooth",
            is: &["true"],
            rows: CONTRAST,
        },
    ];
    let outside = ProcessingDefinition {
        tool: ToolDefinition {
            tabs: Box::leak(Box::new([
                Tab {
                    id: Some("main"),
                    rows: with_mode(&[]),
                },
                Tab {
                    id: Some("fine"),
                    rows: OUTSIDE,
                },
            ])),
            ..PAGE.tool
        },
        ..PAGE
    };
    assert_eq!(outside.check(), Err(DefinitionError::Hidden("smooth")));
    // The mask's toggle shown only with the local Laplacian filter: rows that follow
    // it must be in that mode too, for those values or fewer.
    const IN_MODE: &[Row] = &[Row::Toggle {
        control: "mask",
        end: &[],
    }];
    let follow_mask = |is: &'static [&'static str]| {
        let following: &'static [Row] = Box::leak(Box::new([Row::When {
            control: "mask",
            is: &["true"],
            rows: CONTRAST,
        }]));
        let rows = [
            Row::When {
                control: "mode",
                is: &["laplacian"],
                rows: IN_MODE,
            },
            Row::When {
                control: "mode",
                is,
                rows: following,
            },
        ];
        ProcessingDefinition {
            tool: ToolDefinition {
                after: &[],
                ..page(with_mode(&rows)).tool
            },
            ..page(with_mode(&rows))
        }
        .check()
    };
    assert_eq!(follow_mask(&["laplacian"]), Ok(()));
    assert_eq!(
        follow_mask(&["laplacian", "bilateral"]),
        Err(DefinitionError::Hidden("mask"))
    );
    assert_eq!(
        follow_mask(&["bilateral"]),
        Err(DefinitionError::Hidden("mask"))
    );
}

#[test]
fn a_mode_holds_rows_and_a_group_may_have_none_yet() {
    // A group with nothing behind it yet, as AgX's Show curve before its graph.
    const EMPTY_GROUP: &[Row] = &[
        Row::Slider(Slider::new("contrast")),
        Row::Group(Group {
            id: "empty",
            kind: GroupKind::Collapsible,
            rows: &[],
        }),
    ];
    assert_eq!(page(with_mode(EMPTY_GROUP)).check(), Ok(()));
    const EMPTY_MODE: &[Row] = &[
        Row::Slider(Slider::new("contrast")),
        Row::When {
            control: "mode",
            is: &["laplacian"],
            rows: &[],
        },
    ];
    assert_eq!(
        page(with_mode(EMPTY_MODE)).check(),
        Err(DefinitionError::Empty("mode"))
    );
}

/// A group of `kind` called `id`, holding `rows`.
fn group(id: &'static str, kind: GroupKind, rows: &[Row]) -> Row {
    Row::Group(Group {
        id,
        kind,
        rows: Box::leak(rows.to_vec().into_boxed_slice()),
    })
}

#[test]
fn a_group_holds_its_rows_whatever_its_kind() {
    for kind in [GroupKind::Plain, GroupKind::Collapsible] {
        let held = group("tuning", kind, CONTRAST);
        assert_eq!(held.rows().len(), 1, "{kind:?}");
        assert!(held.controls().is_empty(), "{kind:?}");
        let definition = page(with_mode(std::slice::from_ref(&held)));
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

#[test]
fn groups_have_ids_of_their_own_whatever_their_kind() {
    // FINE_TUNING is on the page's other tab.
    for kind in [GroupKind::Collapsible, GroupKind::Plain] {
        let again = group("fine_tuning", kind, CONTRAST);
        assert_eq!(
            page(with_mode(&[again])).check(),
            Err(DefinitionError::DuplicateGroup("fine_tuning")),
            "{kind:?}"
        );
    }
    let twice = [
        group("look", GroupKind::Plain, CONTRAST),
        group("look", GroupKind::Plain, &[action_line!("auto")]),
    ];
    assert_eq!(
        page(with_mode(&twice)).check(),
        Err(DefinitionError::DuplicateGroup("look"))
    );
    let named = group("Look", GroupKind::Plain, CONTRAST);
    assert_eq!(
        page(with_mode(&[named])).check(),
        Err(DefinitionError::Id("Look"))
    );
    let words = [Row::Slider(Slider::new("contrast").label("High lights"))];
    assert_eq!(
        page(with_mode(&words)).check(),
        Err(DefinitionError::Id("High lights"))
    );
}

#[test]
fn a_slider_s_soft_range_lies_in_order_inside_its_range() {
    // `contrast` holds 0 to 1.
    let soft = |min, max| {
        let rows: &'static [Row] = Box::leak(Box::new([Row::Slider(
            Slider::new("contrast").soft(min, max),
        )]));
        page(with_mode(rows)).check()
    };
    assert_eq!(soft(0.0, 0.5), Ok(()));
    assert_eq!(soft(0.0, 1.0), Ok(()), "the whole range");
    for (min, max) in [
        (0.5, 0.5),
        (0.5, 0.2),
        (-0.1, 0.5),
        (0.5, 1.5),
        (0.0, f32::NAN),
    ] {
        assert_eq!(
            soft(min, max),
            Err(DefinitionError::SoftRange("contrast")),
            "{min} to {max}"
        );
    }
    // Its default may lie outside it, as darktable's may.
    assert_eq!(soft(0.2, 0.5), Ok(()));
    // A coordinate's slider is held to the coordinate's range, −1 to 2.
    let total = |min, max| Row::Slider(Slider::new("total").soft(min, max));
    assert_eq!(viewed(tone(), &[AMOUNT, total(-0.5, 1.5)]), Ok(()));
    assert_eq!(
        viewed(tone(), &[AMOUNT, total(0.0, 3.0)]),
        Err(DefinitionError::SoftRange("total"))
    );
}

/// A tool's setting, darktable's chart for its colour checker.
const CHART: SettingRow = SettingRow {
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

#[test]
fn a_tool_s_settings_are_rows_of_no_control_each_once_and_whole() {
    // In a group of their own, as darktable's colour checker: a group of settings
    // alone holds, and the settings show no control.
    let checker = Row::Group(Group {
        id: "checker",
        kind: GroupKind::Collapsible,
        rows: Box::leak(Box::new([
            Row::Setting(CHART),
            Row::Setting(SettingRow {
                id: "patch_scale",
                kind: ControlKind::Number {
                    min: 0.0,
                    max: 1.0,
                    step: 0.01,
                    default: 0.5,
                },
                decimals: 3,
                track: Track::Plain,
                key: None,
                words: None,
                end: &[],
            }),
        ])),
    });
    let rows = [Row::Slider(Slider::new("contrast")), checker];
    assert_eq!(page(with_mode(&rows)).check(), Ok(()));
    assert!(Row::Setting(CHART).controls().is_empty());
    let twice = [
        Row::Slider(Slider::new("contrast")),
        Row::Setting(CHART),
        Row::Setting(CHART),
    ];
    assert_eq!(
        page(with_mode(&twice)).check(),
        Err(DefinitionError::DuplicateSetting("chart"))
    );
    let setting = |setting| {
        let rows = [Row::Slider(Slider::new("contrast")), Row::Setting(setting)];
        page(with_mode(&rows)).check()
    };
    let named = |id| SettingRow { id, ..CHART };
    assert_eq!(setting(named("Chart")), Err(DefinitionError::Id("Chart")));
    let default_outside = SettingRow {
        kind: ControlKind::Choice {
            options: &["classic"],
            default: 1,
            unported: &[],
        },
        ..CHART
    };
    assert_eq!(
        setting(default_outside),
        Err(DefinitionError::Options("chart"))
    );
    let points = SettingRow {
        kind: ControlKind::Points { default: &[] },
        ..CHART
    };
    assert_eq!(setting(points), Err(DefinitionError::Row("chart")));
    // A key in full and declared words are a utility's (decision 93).
    let keyed = SettingRow {
        key: Some("tools.sample.chart"),
        ..CHART
    };
    let own = Err(DefinitionError::ToolSettingKey("chart"));
    assert_eq!(setting(keyed), own);
}

#[test]
fn an_action_is_a_row_of_no_control_each_once() {
    // In a mode, as AgX's Set from above shows only while adjustments are on.
    let rows = [
        Row::Slider(Slider::new("contrast")),
        action_line!("auto_tune"),
        Row::When {
            control: "mode",
            is: &["laplacian"],
            rows: &[action_line!("set_from_above")],
        },
    ];
    assert_eq!(page(with_mode(&rows)).check(), Ok(()));
    assert!(action_line!("auto_tune").controls().is_empty());
    // A line of buttons shows its control, and its buttons' ids are actions'.
    let buttons = Row::Line {
        start: LineStart::Control("contrast"),
        readout: None,
        end: Box::leak(Box::new([button("auto_tune")])),
    };
    assert_eq!(buttons.controls(), ["contrast"]);
    // `tabs` is the tool's tabs' action, never an end item's.
    let reserved = [action_line!("tabs")];
    assert_eq!(
        page(with_mode(&reserved)).check(),
        Err(DefinitionError::ReservedAction("tabs"))
    );
    let clash = [buttons, action_line!("auto_tune")];
    assert_eq!(
        page(with_mode(&clash)).check(),
        Err(DefinitionError::DuplicateAction("auto_tune"))
    );
    let twice = [
        Row::Slider(Slider::new("contrast")),
        action_line!("auto_tune"),
        action_line!("auto_tune"),
    ];
    assert_eq!(
        page(with_mode(&twice)).check(),
        Err(DefinitionError::DuplicateAction("auto_tune"))
    );
    let named = [
        Row::Slider(Slider::new("contrast")),
        action_line!("Auto tune"),
    ];
    assert_eq!(
        page(with_mode(&named)).check(),
        Err(DefinitionError::Id("Auto tune"))
    );
}

/// [`page`] with a line of buttons and action lines, five actions in all, adding
/// `menus` to context menus.
fn with_menus(menus: &[MenuItem]) -> ProcessingDefinition {
    let rows = [
        Row::Line {
            start: LineStart::Control("contrast"),
            readout: None,
            end: Box::leak(Box::new([button("rotate")])),
        },
        action_line!("auto_tune"),
        action_line!("set_from_above"),
        action_line!("pick"),
        action_line!("clear"),
    ];
    ProcessingDefinition {
        tool: ToolDefinition {
            menus: Box::leak(menus.to_vec().into_boxed_slice()),
            ..page(with_mode(&rows)).tool
        },
        ..page(with_mode(&rows))
    }
}

/// The item naming `action` at `place`, in View's section.
const fn item(place: Place, action: &'static str) -> MenuItem {
    MenuItem {
        place,
        section: Section::VIEW,
        order: 100,
        entry: MenuEntry::Action(action),
    }
}

/// The submenu `title` of `actions` at `place`, in View's section.
fn submenu(place: Place, title: &'static str, actions: &[&'static str]) -> MenuItem {
    MenuItem {
        entry: MenuEntry::Submenu {
            title,
            actions: Box::leak(actions.to_vec().into_boxed_slice()),
        },
        ..item(place, "")
    }
}

/// Decision 91: a tool's context menu items name its own actions, a row's or a
/// button's, each once in its place though in several places, and at most two in the
/// photo's and a thumbnail's menus and four in ⋯.
#[test]
fn a_tool_s_menu_items_name_its_actions_once_each_within_each_place_s_limit() {
    assert_eq!(with_menus(&[]).check(), Ok(()));
    let each = with_menus(&[
        item(Place::Photo, "auto_tune"),
        item(Place::Photo, "rotate"),
        item(Place::Thumbnail, "auto_tune"),
        item(Place::Options, "auto_tune"),
    ]);
    assert_eq!(each.check(), Ok(()));
    // An item naming none of its actions, as one naming a registry action of the app's.
    let unknown = with_menus(&[item(Place::Photo, "reset")]);
    assert_eq!(
        unknown.check(),
        Err(DefinitionError::UnknownMenuAction("reset"))
    );
    let twice = with_menus(&[
        item(Place::Options, "rotate"),
        item(Place::Options, "rotate"),
    ]);
    assert_eq!(
        twice.check(),
        Err(DefinitionError::DuplicateMenuItem("rotate"))
    );
    // The same action at the same place is listed twice whatever its order or section.
    let moved = |section, order| MenuItem {
        section,
        order,
        ..item(Place::Photo, "rotate")
    };
    for other in [moved(Section::VIEW, 200), moved(Section::EXPORT, 100)] {
        let twice = [moved(Section::VIEW, 100), other];
        assert_eq!(
            check_menus(&twice),
            Err(DefinitionError::DuplicateMenuItem("rotate")),
            "{other:?}"
        );
    }
    // Up to each place's limit, and one more.
    let actions = ["auto_tune", "rotate", "set_from_above", "pick", "clear"];
    for (place, most) in [
        (Place::Photo, 2),
        (Place::Thumbnail, 2),
        (Place::Options, 4),
    ] {
        assert_eq!(place.most(), most);
        let items: Vec<MenuItem> = actions.iter().map(|a| item(place, a)).collect();
        assert_eq!(with_menus(&items[..most]).check(), Ok(()), "{place:?}");
        assert_eq!(
            with_menus(&items[..=most]).check(),
            Err(DefinitionError::MenuItems(place))
        );
    }
    // The same limits hold a utility's items, which name the registry's actions.
    let history = [
        item(Place::Photo, "reset"),
        item(Place::Thumbnail, "reset"),
        item(Place::Options, "reset"),
    ];
    assert_eq!(check_menus(&history), Ok(()));
    let crowded = [
        item(Place::Photo, "reset"),
        item(Place::Photo, "undo"),
        item(Place::Photo, "redo"),
    ];
    assert_eq!(
        check_menus(&crowded),
        Err(DefinitionError::MenuItems(Place::Photo))
    );
}

/// Decision 91: a tool's submenu holds its own actions, one to eight, each once and
/// none listed beside it in its place too, and counts as one item towards the limit.
#[test]
fn a_tool_s_submenu_holds_one_to_eight_of_its_own_actions_and_counts_as_one() {
    let turn = |actions: &[&'static str]| submenu(Place::Photo, "tool-page-title", actions);
    let both = with_menus(&[
        turn(&["rotate", "auto_tune", "pick", "clear"]),
        item(Place::Photo, "set_from_above"),
    ]);
    assert_eq!(both.check(), Ok(()));
    let unknown = with_menus(&[turn(&["rotate", "spin"])]);
    assert_eq!(
        unknown.check(),
        Err(DefinitionError::UnknownMenuAction("spin"))
    );
    let empty = with_menus(&[turn(&[])]);
    assert_eq!(
        empty.check(),
        Err(DefinitionError::SubmenuItems("tool-page-title"))
    );
    let nine = [&["rotate"; 1][..], &["clear"; 8]].concat();
    assert_eq!(
        check_menus(&[turn(&nine)]),
        Err(DefinitionError::SubmenuItems("tool-page-title"))
    );
    let inside = with_menus(&[turn(&["rotate", "pick", "rotate"])]);
    assert_eq!(
        inside.check(),
        Err(DefinitionError::DuplicateMenuItem("rotate"))
    );
    let beside = with_menus(&[turn(&["rotate", "pick"]), item(Place::Photo, "pick")]);
    assert_eq!(
        beside.check(),
        Err(DefinitionError::DuplicateMenuItem("pick"))
    );
    // Beside it in another place, as on a thumbnail.
    let elsewhere = with_menus(&[turn(&["rotate"]), item(Place::Thumbnail, "rotate")]);
    assert_eq!(elsewhere.check(), Ok(()));
    let crowded = with_menus(&[
        turn(&["rotate"]),
        item(Place::Photo, "pick"),
        item(Place::Photo, "clear"),
    ]);
    assert_eq!(
        crowded.check(),
        Err(DefinitionError::MenuItems(Place::Photo))
    );
}

/// [`with_menus`]'s page, its five actions offering `items` for the Toolbar.
fn with_toolbar(items: &[ToolbarItem]) -> ProcessingDefinition {
    let page = with_menus(&[]);
    ProcessingDefinition {
        tool: ToolDefinition {
            toolbar: Box::leak(items.to_vec().into_boxed_slice()),
            ..page.tool
        },
        ..page
    }
}

/// The toolbar item offering `action`, with no icon of its own.
const fn offered(action: &'static str) -> ToolbarItem {
    ToolbarItem { action, icon: None }
}

/// Decision 92: a processing tool's toolbar items name its own actions, a row's or a
/// button's, each once, with an icon unless a button's, two at most; an empty action,
/// one of the app's, a repeat, an action row's with no icon and a third item are
/// refused.
#[test]
fn a_tool_s_toolbar_items_name_its_actions_once_each_two_at_most() {
    assert_eq!(with_toolbar(&[]).check(), Ok(()));
    let with_icon = |action| ToolbarItem {
        icon: Some("wand"),
        ..offered(action)
    };
    let both = [offered("rotate"), with_icon("auto_tune")];
    assert_eq!(with_toolbar(&both).check(), Ok(()));
    assert_eq!(with_toolbar(&[with_icon("rotate")]).check(), Ok(()));
    for (items, why) in [
        (
            vec![offered("spin")],
            DefinitionError::UnknownToolbarAction("spin"),
        ),
        // A registry action of the app's, which only a utility names.
        (
            vec![offered("undo")],
            DefinitionError::UnknownToolbarAction("undo"),
        ),
        (vec![offered("")], DefinitionError::UnknownToolbarAction("")),
        (
            vec![offered("rotate"), with_icon("rotate")],
            DefinitionError::DuplicateToolbarItem("rotate"),
        ),
        // An action row's, which has no button to take an icon from.
        (
            vec![offered("auto_tune")],
            DefinitionError::ToolbarIcon("auto_tune"),
        ),
        (
            vec![offered("rotate"), with_icon("pick"), with_icon("clear")],
            DefinitionError::ToolbarItems,
        ),
    ] {
        assert_eq!(with_toolbar(&items).check(), Err(why), "{items:?}");
    }
    assert_eq!(MOST_ON_TOOLBAR, 2);
}

/// Decision 91: a tool's item stands from Edit's section up to, not including, the
/// layout's, and in Edit's after Reset, at order 200 or more.
#[test]
fn a_tool_s_item_stands_between_edit_and_layout_after_reset() {
    let at = |section, order| MenuItem {
        section: Section(section),
        order,
        ..item(Place::Photo, "pick")
    };
    for fine in [at(1000, 200), at(2000, 100), at(4500, 100), at(8999, 100)] {
        assert_eq!(with_menus(&[fine]).check(), Ok(()), "{fine:?}");
    }
    for (outside, why) in [
        (at(999, 100), DefinitionError::MenuSection("pick")),
        (at(0, 100), DefinitionError::MenuSection("pick")),
        (at(9000, 100), DefinitionError::MenuSection("pick")),
        (at(1000, 100), DefinitionError::MenuOrder("pick")),
        (at(1000, 199), DefinitionError::MenuOrder("pick")),
    ] {
        assert_eq!(
            with_menus(&[outside]).check(),
            Err(why.clone()),
            "{outside:?}"
        );
        assert_eq!(check_section(&outside), Err(why));
    }
    // A submenu is named by its title.
    let turn = MenuItem {
        section: Section::LAYOUT,
        ..submenu(Place::Photo, "tool-page-title", &["pick"])
    };
    assert_eq!(
        check_section(&turn),
        Err(DefinitionError::MenuSection("tool-page-title"))
    );
}

/// A picker writing `contrast` and `detail` and reading the chart, as Exposure's
/// writes its exposure and black and reads its area mode and target.
const LEVEL: Picker = Picker {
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
};

/// [`PAGE`] with `pickers`, the chart's setting and `rows` on its first tab.
fn picking(pickers: &[Picker], rows: &[Row]) -> Result<(), DefinitionError> {
    let mut all = vec![Row::Setting(CHART)];
    all.extend(rows.iter().cloned());
    ProcessingDefinition {
        pickers: Box::leak(pickers.into()),
        ..page(with_mode(&all))
    }
    .check()
}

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
    picker: "level",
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
        picker: "dot",
    };
    let shown = ToolCursor {
        cursor: CursorDef {
            id: "shown",
            ..dot.cursor
        },
        picker: "shown",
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
            vec![naming("spot")],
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

/// A readout stands in a line of pickers' label's place: none with a label, one with
/// texts, each named once, its id unique among the tool's readouts; and its words follow
/// from its ids.
#[test]
fn a_readout_takes_a_line_s_label_s_place() {
    const CONTRAST: Row = Row::Slider(Slider::new("contrast"));
    const CCT: ReadoutDef = ReadoutDef {
        id: "cct",
        texts: &["daylight", "undefined"],
        decimals: 0,
        swatch: true,
    };
    let row = |start, readout| Row::Line {
        start,
        readout: Some(readout),
        end: &[End::Picker("level")],
    };
    let none = LineStart::None;
    assert_eq!(picking(&[LEVEL], &[CONTRAST, row(none, CCT)]), Ok(()));
    let refused = |rows: &[Row]| picking(&[LEVEL], rows);
    assert_eq!(
        refused(&[CONTRAST, row(LineStart::Label("auto_tune"), CCT)]),
        Err(DefinitionError::Readout("cct"))
    );
    for readout in [
        ReadoutDef { texts: &[], ..CCT },
        ReadoutDef {
            texts: &["daylight", "daylight"],
            ..CCT
        },
        ReadoutDef {
            texts: &["Daylight"],
            ..CCT
        },
        ReadoutDef { id: "CCT", ..CCT },
    ] {
        assert_eq!(
            refused(&[CONTRAST, row(none, readout)]),
            Err(DefinitionError::Readout(readout.id))
        );
    }
    // Two lines of pickers, two readouts by one id.
    let spot = Picker {
        id: "spot",
        ..LEVEL
    };
    let other = Row::Line {
        start: LineStart::None,
        readout: Some(CCT),
        end: &[End::Picker("spot")],
    };
    assert_eq!(
        picking(&[LEVEL, spot], &[CONTRAST, row(none, CCT), other]),
        Err(DefinitionError::Readout("cct"))
    );
    // Its words: each text's and its tooltip, and the swatch's.
    let rows: &'static [Row] = Box::leak(Box::new([CONTRAST, row(none, CCT)]));
    let definition = ProcessingDefinition {
        pickers: &[LEVEL],
        ..page(with_mode(rows))
    };
    let ids = crate::messages::of(&definition);
    for id in [
        "tool-page-readout-cct-daylight",
        "tool-page-readout-cct-daylight-promise",
        "tool-page-readout-cct-undefined",
        "tool-page-readout-cct-undefined-promise",
        "tool-page-readout-cct-swatch",
    ] {
        assert!(ids.iter().any(|found| found == id), "{id}: {ids:?}");
    }
}

#[test]
fn a_picker_is_in_exactly_one_row_a_slider_s_end_or_a_line() {
    const CONTRAST: Row = Row::Slider(Slider::new("contrast"));
    const QUAD: Row = Row::Slider(Slider::new("contrast").end(End::Picker("level")));
    assert!(QUAD.pickers().eq(["level"]));
    assert_eq!(picking(&[LEVEL], &[QUAD]), Ok(()));
    let buttons = |start, pickers: &[&'static str]| Row::Line {
        start,
        readout: None,
        end: Box::leak(pickers.iter().map(|&id| End::Picker(id)).collect()),
    };
    // A line of pickers shows no control, with a label or none.
    let row = buttons(LineStart::Label("auto_tune"), &["level"]);
    assert!(row.controls().is_empty());
    assert!(row.pickers().eq(["level"]));
    assert_eq!(picking(&[LEVEL], &[CONTRAST, row.clone()]), Ok(()));
    let unlabelled = buttons(LineStart::None, &["level", "spot"]);
    assert!(unlabelled.pickers().eq(["level", "spot"]));
    let spot = Picker {
        id: "spot",
        ..LEVEL
    };
    assert_eq!(picking(&[LEVEL, spot], &[CONTRAST, unlabelled]), Ok(()));
    // Pickers are a namespace of their own: one takes its slider's control's id.
    let contrast = Picker {
        id: "contrast",
        ..LEVEL
    };
    let own = Row::Slider(Slider::new("contrast").end(End::Picker("contrast")));
    assert_eq!(picking(&[contrast], &[own]), Ok(()));
    let rows = |rows| {
        Err(DefinitionError::PickerRows {
            picker: "level",
            rows,
        })
    };
    assert_eq!(picking(&[LEVEL], &[CONTRAST]), rows(0));
    assert_eq!(picking(&[LEVEL], &[QUAD, row.clone()]), rows(2));
    let twice = buttons(LineStart::None, &["level", "level"]);
    assert_eq!(picking(&[LEVEL], &[CONTRAST, twice]), rows(2));
    assert_eq!(
        picking(&[], &[QUAD]),
        Err(DefinitionError::UnknownPicker("level"))
    );
    assert_eq!(
        picking(&[LEVEL], &[QUAD, buttons(LineStart::None, &[])]),
        Err(DefinitionError::EmptyLine)
    );
    let label = LineStart::Label("Auto");
    assert_eq!(
        picking(&[LEVEL], &[CONTRAST, buttons(label, &["level"])]),
        Err(DefinitionError::Id("Auto"))
    );
    // Its label is a plain group's title, sharing its words, so never a group's id.
    let label = Row::Group(Group {
        id: "auto_tune",
        kind: GroupKind::Plain,
        rows: &[CONTRAST],
    });
    assert_eq!(
        picking(&[LEVEL], &[label, row]),
        Err(DefinitionError::DuplicateGroup("auto_tune"))
    );
}

/// An action at a line's end: `id`, its face and whether it is ported.
fn action(id: &'static str, face: Face, unported: bool) -> End {
    End::Action(ActionEnd {
        id,
        face,
        menu: &[],
        reads: &[],
        unported,
    })
}

/// A line of `end` after `start`, with `readout`.
fn line(start: LineStart, readout: Option<ReadoutDef>, end: &[End]) -> Row {
    Row::Line {
        start,
        readout,
        end: Box::leak(end.into()),
    }
}

/// A line of any shape is drawn (decision 107): pickers, icon or text actions, after
/// no start, a label, a control or a readout, ported or not, and a toggle takes end
/// items after its switch.
#[test]
fn a_line_and_a_toggle_take_end_items_of_any_shape() {
    const CCT: ReadoutDef = ReadoutDef {
        id: "cct",
        texts: &["daylight"],
        decimals: 0,
        swatch: true,
    };
    let icon = Face::Icon(ButtonIcon::RotateLeft);
    let control = LineStart::Control("contrast");
    let label = LineStart::Label("auto_tune");
    let lines = [
        line(label, None, &[End::Picker("level")]),
        line(LineStart::None, Some(CCT), &[End::Picker("level")]),
        line(control, None, &[action("rotate", icon, false)]),
        line(LineStart::None, None, &[action("auto", Face::Text, true)]),
        // Mixed lines, pickers and actions of either face, ported or not.
        line(
            label,
            None,
            &[End::Picker("level"), action("rotate", icon, false)],
        ),
        line(
            LineStart::None,
            Some(CCT),
            &[action("auto", Face::Text, false), End::Picker("level")],
        ),
        line(control, None, &[action("rotate", icon, true)]),
        line(
            LineStart::None,
            None,
            &[
                action("auto", Face::Text, false),
                action("again", Face::Text, true),
            ],
        ),
    ];
    for row in lines {
        // Contrast shown, and the picker in one place.
        let mut rows = vec![row.clone()];
        if row.controls().is_empty() {
            rows.push(Row::Slider(Slider::new("contrast")));
        }
        if row.pickers().next().is_none() {
            rows.push(line(LineStart::None, None, &[End::Picker("level")]));
        }
        assert_eq!(picking(&[LEVEL], &rows), Ok(()), "{rows:?}");
    }
    // A toggle with a text action after its switch, its fine tuning's.
    const FINE: Row = Row::Group(Group {
        id: "fine_tuning",
        kind: GroupKind::Collapsible,
        rows: &[
            Row::Toggle {
                control: "smooth",
                end: &[End::Action(ActionEnd {
                    id: "auto",
                    face: Face::Text,
                    menu: &[],
                    reads: &[],
                    unported: false,
                })],
            },
            Row::When {
                control: "smooth",
                is: &["true"],
                rows: &[Row::Slider(Slider::new("radius"))],
            },
        ],
    });
    let toggled = ProcessingDefinition {
        tool: ToolDefinition {
            tabs: Box::leak(Box::new([
                Tab {
                    id: Some("main"),
                    rows: with_mode(CONTRAST),
                },
                Tab {
                    id: Some("fine"),
                    rows: &[FINE],
                },
            ])),
            ..PAGE.tool
        },
        ..PAGE
    };
    assert_eq!(toggled.check(), Ok(()));
    // A slider's one end item is a picker.
    let ends = Row::Slider(Slider::new("contrast").end(action("rotate", icon, false)));
    assert_eq!(
        picking(&[], &[ends]),
        Err(DefinitionError::EndNotDrawn("contrast"))
    );
    // A line holds at least one end item.
    assert_eq!(
        picking(&[], &[line(control, None, &[])]),
        Err(DefinitionError::EmptyLine)
    );
    // An action's id is the tool's once, a line's or a toggle's.
    let twice = [
        line(control, None, &[action("rotate", icon, false)]),
        line(
            LineStart::None,
            None,
            &[action("rotate", Face::Text, false)],
        ),
    ];
    assert_eq!(
        picking(&[], &twice),
        Err(DefinitionError::DuplicateAction("rotate"))
    );
}

/// An action is never called as a control is: one availability rule takes either's id
/// (decision 107).
#[test]
fn an_action_is_never_called_as_a_control() {
    let rows = [
        line(
            LineStart::None,
            None,
            &[action("detail", Face::Text, false)],
        ),
        Row::Slider(Slider::new("contrast")),
    ];
    assert_eq!(
        picking(&[], &rows),
        Err(DefinitionError::ActionIsControl("detail"))
    );
}

/// A menu is an icon button's, of 2 to `MOST_IN_SUBMENU` actions, each snake_case and
/// unique among the tool's actions, none a control's; its button runs nothing, so no
/// context menu or toolbar item may name it (decision 107).
#[test]
fn a_menu_is_an_icon_button_s_of_two_to_eight_actions() {
    let icon = Face::Icon(ButtonIcon::PrimariesMenu);
    let menu = |face, menu: &'static [&'static str]| {
        line(
            LineStart::Label("reset"),
            None,
            &[End::Action(ActionEnd {
                id: "reset",
                face,
                menu,
                reads: &[],
                unported: false,
            })],
        )
    };
    let contrast = Row::Slider(Slider::new("contrast"));
    let check = |row: Row| picking(&[], &[row, contrast.clone()]);
    assert_eq!(check(menu(icon, &["soft", "plain"])), Ok(()));
    let refused = |id| Err(DefinitionError::ActionMenu(id));
    assert_eq!(
        check(menu(Face::Text, &["soft", "plain"])),
        refused("reset")
    );
    assert_eq!(check(menu(icon, &["soft"])), refused("reset"));
    let nine: &'static [&'static str] = &["a", "b", "c", "d", "e", "f", "g", "h", "i"];
    assert_eq!(check(menu(icon, nine)), refused("reset"));
    assert_eq!(
        check(menu(icon, &["soft", "Plain"])),
        Err(DefinitionError::Id("Plain"))
    );
    assert_eq!(
        check(menu(icon, &["soft", "soft"])),
        Err(DefinitionError::DuplicateAction("soft"))
    );
    // Its button's id among them, which a menu's item would name twice.
    assert_eq!(
        check(menu(icon, &["soft", "reset"])),
        Err(DefinitionError::DuplicateAction("reset"))
    );
    assert_eq!(
        check(menu(icon, &["soft", "detail"])),
        Err(DefinitionError::ActionIsControl("detail"))
    );
}

/// A warning is a slider's end item alone, its id snake_case and the tool's once
/// (decision 107).
#[test]
fn a_warning_is_a_slider_s_alone() {
    let warned = Row::Slider(Slider::new("contrast").end(End::Warning("flat")));
    assert_eq!(picking(&[], &[warned]), Ok(()));
    let on_line = line(LineStart::Label("look"), None, &[End::Warning("flat")]);
    let contrast = Row::Slider(Slider::new("contrast"));
    assert_eq!(
        picking(&[], &[on_line, contrast]),
        Err(DefinitionError::WarningPlace("flat"))
    );
    let mode = Row::Choice {
        control: "mode",
        style: ChoiceStyle::List,
        end: &[End::Warning("flat")],
    };
    assert_eq!(
        page(with_mode(&[mode])).check(),
        Err(DefinitionError::WarningPlace("flat"))
    );
    let named = Row::Slider(Slider::new("contrast").end(End::Warning("Flat")));
    assert_eq!(picking(&[], &[named]), Err(DefinitionError::Id("Flat")));
    // A warned slider's other checks hold too: its soft range and its own words.
    let soft = Row::Slider(
        Slider::new("contrast")
            .soft(0.8, 0.2)
            .end(End::Warning("flat")),
    );
    assert_eq!(
        picking(&[], &[soft]),
        Err(DefinitionError::SoftRange("contrast"))
    );
    let words = Row::Slider(
        Slider::new("contrast")
            .label("Words")
            .end(End::Warning("flat")),
    );
    assert_eq!(picking(&[], &[words]), Err(DefinitionError::Id("Words")));
}

/// The facts a tool publishes are snake_case, each once (decision 107).
#[test]
fn a_tool_publishes_each_fact_once() {
    let publishing = |publishes: &'static [&'static str]| {
        ProcessingDefinition {
            publishes,
            ..DEFINITION
        }
        .check()
    };
    assert_eq!(publishing(&["level"]), Ok(()));
    assert_eq!(
        publishing(&["level", "level"]),
        Err(DefinitionError::DuplicatePublished("level"))
    );
    assert_eq!(publishing(&["Level"]), Err(DefinitionError::Id("Level")));
}

/// A choice's and a setting's end items wait for decision 107's next steps.
#[test]
fn a_choice_and_a_setting_take_no_end_item_yet() {
    let end: &'static [End] = &[End::Picker("level")];
    let choice = Row::Choice {
        control: "mode",
        style: ChoiceStyle::List,
        end,
    };
    let setting = Row::Setting(SettingRow { end, ..CHART });
    for (row, id) in [(choice, "mode"), (setting, "chart")] {
        assert_eq!(
            page(with_mode(&[row])).check(),
            Err(DefinitionError::EndNotDrawn(id))
        );
    }
}

/// A processing tool's fields wait for Lens correction's port, which brings fields of
/// controls: a line of fields of settings is a utility's alone.
#[test]
fn a_processing_tool_takes_no_fields_row_yet() {
    const WIDTH: SettingRow = SettingRow {
        id: "width",
        kind: ControlKind::Number {
            min: 0.0,
            max: 100.0,
            step: 1.0,
            default: 0.0,
        },
        key: Some("sample.width"),
        ..CHART
    };
    const HEIGHT: SettingRow = SettingRow {
        id: "height",
        key: Some("sample.height"),
        ..WIDTH
    };
    let fields = Row::Fields(Fields {
        id: "size",
        words: "sample-size",
        fields: &[
            Field {
                setting: WIDTH,
                before: None,
                unit: None,
            },
            Field {
                setting: HEIGHT,
                before: Some(Separator::Times),
                unit: None,
            },
        ],
    });
    assert_eq!(fields.setting_rows().count(), 2);
    assert!(fields.controls().is_empty());
    assert_eq!(
        page(with_mode(&[fields])).check(),
        Err(DefinitionError::Fields("size"))
    );
}

/// A fact is a utility's read-only row (decision 110), never a processing tool's.
#[test]
fn a_processing_tool_takes_no_fact() {
    let fact = Row::Fact(Fact {
        id: "make",
        shown: true,
        cut: Cut::End,
        end: None,
    });
    assert!(fact.controls().is_empty());
    assert_eq!(
        page(with_mode(&[fact])).check(),
        Err(DefinitionError::Fact("make"))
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

/// A preset row's option that turns a picker on, as White balance's Settings' from
/// image area turns `spot` on, is that picker's one place while the row is drawn: an
/// option of the row, named once, and a picker of the tool.
#[test]
fn a_preset_row_s_option_is_a_picker_s_one_place() {
    const LOOK: Row = Row::Preset {
        preset: "look",
        style: ChoiceStyle::List,
    };
    const CONTRAST: Row = Row::Slider(Slider::new("contrast"));
    const QUAD: Row = Row::Slider(Slider::new("contrast").end(End::Picker("level")));
    let with = |turning: &[(&'static str, &'static str)], rows: &[Row]| {
        let mut all = vec![Row::Setting(CHART)];
        all.extend(rows.iter().cloned());
        ProcessingDefinition {
            pickers: &[LEVEL],
            preset_rows: Box::leak(Box::new([PresetRow {
                id: "look",
                options: &["soft", "spot"],
                controls: &["amount"],
                pickers: Box::leak(turning.into()),
            }])),
            ..page(with_mode(&all))
        }
        .check()
    };
    assert_eq!(with(&[("spot", "level")], &[LOOK, CONTRAST]), Ok(()));
    let rows = |rows| {
        Err(DefinitionError::PickerRows {
            picker: "level",
            rows,
        })
    };
    // Placed both by an option and in a row, or by an option of a row not drawn.
    assert_eq!(with(&[("spot", "level")], &[LOOK, QUAD]), rows(2));
    assert_eq!(with(&[("spot", "level")], &[CONTRAST]), rows(0));
    // The option is the row's, once, and the picker the tool's.
    for turning in [
        &[("sharp", "level")][..],
        &[("spot", "level"), ("spot", "level")],
        &[("spot", "missing")],
    ] {
        assert_eq!(
            with(turning, &[LOOK, QUAD]),
            Err(DefinitionError::PresetPickers("look")),
            "{turning:?}"
        );
    }
}

#[test]
fn a_picker_writes_the_tool_s_controls_and_reads_its_settings_each_once() {
    let quad = |picker| Row::Slider(Slider::new("contrast").end(End::Picker(picker)));
    let one = |picker: Picker| picking(&[picker], &[quad(picker.id)]);
    // One that only shows writes nothing and reads nothing.
    let shows = Picker {
        writes: &[],
        settings: &[],
        ..LEVEL
    };
    assert_eq!(one(shows), Ok(()));
    let named = Picker {
        id: "Level",
        ..LEVEL
    };
    assert_eq!(one(named), Err(DefinitionError::Id("Level")));
    assert_eq!(
        picking(&[LEVEL, LEVEL], &[quad("level")]),
        Err(DefinitionError::DuplicatePicker("level"))
    );
    let writes = |writes| one(Picker { writes, ..LEVEL });
    let wrong = Err(DefinitionError::PickerWrites("level"));
    assert_eq!(writes(&["gamma"]), wrong);
    assert_eq!(writes(&["contrast", "contrast"]), wrong);
    let settings = |settings| one(Picker { settings, ..LEVEL });
    let wrong = Err(DefinitionError::PickerSettings("level"));
    // A setting is a row's, never a control.
    assert_eq!(settings(&["mode"]), wrong);
    assert_eq!(settings(&["chart", "chart"]), wrong);
}

/// A number setting, as Exposure's Lightness.
const SCALE: SettingRow = SettingRow {
    id: "scale",
    kind: ControlKind::Number {
        min: 0.0,
        max: 100.0,
        step: 1.0,
        default: 50.0,
    },
    decimals: 1,
    track: Track::Lightness,
    key: None,
    words: None,
    end: &[],
};

/// `rows` after Contrast's row and the chart's setting, on [`PAGE`]'s first tab.
fn following(rows: &[Row]) -> Result<(), DefinitionError> {
    let mut all = vec![Row::Slider(Slider::new("contrast")), Row::Setting(CHART)];
    all.extend(rows.iter().cloned());
    page(with_mode(&all)).check()
}

/// Rows following the chart's setting for `is`.
fn when_chart(is: &'static [&'static str], rows: &[Row]) -> Row {
    Row::WhenSetting {
        setting: "chart",
        is,
        rows: Box::leak(rows.into()),
    }
}

#[test]
fn rows_follow_a_choice_setting_for_options_it_has_and_hold_no_control() {
    // As Exposure's Lightness follows Picker target (decision 88).
    let scale = [Row::Setting(SCALE)];
    let row = when_chart(&["passport"], &scale);
    assert_eq!(following(std::slice::from_ref(&row)), Ok(()));
    assert!(row.controls().is_empty());
    assert_eq!(row.rows().len(), 1);
    // For several options, and in a mode or a group with its setting.
    let both = when_chart(&["classic", "passport"], &scale);
    assert_eq!(following(&[both]), Ok(()));
    let grouped = Row::Group(Group {
        id: "checker",
        kind: GroupKind::Collapsible,
        rows: Box::leak(Box::new([Row::Setting(CHART), row.clone()])),
    });
    let rows = [Row::Slider(Slider::new("contrast")), grouped];
    assert_eq!(page(with_mode(&rows)).check(), Ok(()));

    let wrong = Err(DefinitionError::SettingCondition("chart"));
    // An option the setting lacks, or none.
    assert_eq!(following(&[when_chart(&["pocket"], &scale)]), wrong);
    assert_eq!(following(&[when_chart(&[], &scale)]), wrong);
    // A control among the rows: what shows on the edit never follows the app's.
    let contrast = [Row::Slider(Slider::new("contrast"))];
    let rows = [Row::Setting(CHART), when_chart(&["passport"], &contrast)];
    assert_eq!(page(with_mode(&rows)).check(), wrong);
    // The setting among its own rows.
    let itself = [Row::Setting(CHART)];
    assert_eq!(following(&[when_chart(&["passport"], &itself)]), wrong);
    // Not a choice setting of the tool: a number, a control, or none.
    let scaled = Row::WhenSetting {
        setting: "scale",
        is: &["passport"],
        rows: Box::leak(Box::new([action_line!("reset")])),
    };
    assert_eq!(
        following(&[Row::Setting(SCALE), scaled]),
        Err(DefinitionError::SettingCondition("scale"))
    );
    let mode = Row::WhenSetting {
        setting: "mode",
        is: &["bilateral"],
        rows: Box::leak(Box::new([Row::Setting(SCALE)])),
    };
    assert_eq!(
        following(&[mode]),
        Err(DefinitionError::SettingCondition("mode"))
    );
    // No rows.
    assert_eq!(
        following(&[when_chart(&["passport"], &[])]),
        Err(DefinitionError::Empty("chart"))
    );
    // Where its setting is not sure to show: in a group it is outside, or in a mode.
    let grouped = Row::Group(Group {
        id: "checker",
        kind: GroupKind::Collapsible,
        rows: Box::leak(Box::new([Row::Setting(CHART)])),
    });
    let rows = [
        Row::Slider(Slider::new("contrast")),
        grouped,
        when_chart(&["passport"], &scale),
    ];
    assert_eq!(
        page(with_mode(&rows)).check(),
        Err(DefinitionError::Hidden("chart"))
    );
    let moded = Row::When {
        control: "mode",
        is: &["bilateral"],
        rows: Box::leak(Box::new([Row::Setting(CHART)])),
    };
    let rows = [
        Row::Slider(Slider::new("contrast")),
        moded,
        when_chart(&["passport"], &scale),
    ];
    assert_eq!(
        page(with_mode(&rows)).check(),
        Err(DefinitionError::Hidden("chart"))
    );
}

#[test]
fn a_picker_s_words_follow_a_choice_setting_of_the_tool() {
    let quad = Row::Slider(Slider::new("contrast").end(End::Picker("level")));
    let by = |words_by, more: &[Row]| {
        let mut rows = vec![quad.clone()];
        rows.extend(more.iter().cloned());
        picking(&[Picker { words_by, ..LEVEL }], &rows)
    };
    assert_eq!(by(None, &[]), Ok(()));
    assert_eq!(by(Some("chart"), &[]), Ok(()));
    assert_eq!(DEFINITION.choice_setting("chart"), None);
    let wrong = Err(DefinitionError::WordsBy("level"));
    // A setting the tool lacks, a control, or a number.
    assert_eq!(by(Some("gamma"), &[]), wrong);
    assert_eq!(by(Some("mode"), &[]), wrong);
    assert_eq!(by(Some("scale"), &[Row::Setting(SCALE)]), wrong);
}

/// A reference row (decision 88): its picker one that writes no control, shown there
/// alone, and its two settings the tool's, which a picker may then read.
#[test]
fn a_reference_row_names_a_picker_that_writes_nothing_and_two_settings() {
    const MEASURE: Picker = Picker {
        id: "measure",
        writes: &[],
        settings: &["reference_l"],
        ..LEVEL
    };
    let reference = |picker, lightness, photo| Row::Reference {
        picker,
        lightness,
        photo,
    };
    let row = reference("measure", "reference_l", "reference_photo");
    assert!(row.controls().is_empty());
    assert!(row.pickers().eq(["measure"]));
    let contrast = Row::Slider(Slider::new("contrast"));
    assert_eq!(
        picking(&[MEASURE], &[contrast.clone(), row.clone()]),
        Ok(())
    );
    // Another picker may read its L, as Exposure's does.
    let quad = Row::Slider(Slider::new("contrast").end(End::Picker("level")));
    let reads = Picker {
        settings: &["chart", "reference_l"],
        ..LEVEL
    };
    assert_eq!(picking(&[reads, MEASURE], &[quad, row.clone()]), Ok(()));
    // Its picker writes no control, is the tool's, and shows nowhere else.
    let writes = Picker {
        writes: &["detail"],
        ..MEASURE
    };
    assert_eq!(
        picking(&[writes], &[contrast.clone(), row.clone()]),
        Err(DefinitionError::ReferenceWrites("measure"))
    );
    assert_eq!(
        picking(&[], &[contrast.clone(), row.clone()]),
        Err(DefinitionError::UnknownPicker("measure"))
    );
    let twice = Row::Slider(Slider::new("contrast").end(End::Picker("measure")));
    assert_eq!(
        picking(&[MEASURE], &[twice, row]),
        Err(DefinitionError::PickerRows {
            picker: "measure",
            rows: 2
        })
    );
    // Its settings are ids of their own among the tool's.
    let clash = reference("measure", "chart", "reference_photo");
    assert_eq!(
        picking(&[MEASURE], &[contrast.clone(), clash]),
        Err(DefinitionError::DuplicateSetting("chart"))
    );
    let named = reference("measure", "reference_l", "Photo");
    assert_eq!(
        picking(&[MEASURE], &[contrast, named]),
        Err(DefinitionError::Id("Photo"))
    );
}

/// A last pick row (decision 88) names a picker of the tool that writes controls, once;
/// it shows no control and no picker of its own.
#[test]
fn a_last_pick_row_names_a_picker_that_writes_once() {
    let quad = Row::Slider(Slider::new("contrast").end(End::Picker("level")));
    let last = Row::LastPick { picker: "level" };
    assert!(last.controls().is_empty() && last.pickers().next().is_none());
    assert_eq!(picking(&[LEVEL], &[quad.clone(), last.clone()]), Ok(()));
    let wrong = Err(DefinitionError::LastPick("level"));
    assert_eq!(
        picking(&[LEVEL], &[quad.clone(), last.clone(), last.clone()]),
        wrong
    );
    let shows = Picker {
        writes: &[],
        ..LEVEL
    };
    assert_eq!(picking(&[shows], &[quad.clone(), last.clone()]), wrong);
    let other = Row::LastPick { picker: "spot" };
    assert_eq!(
        picking(&[LEVEL], &[quad, other]),
        Err(DefinitionError::LastPick("spot"))
    );
}

#[test]
fn rows_that_follow_a_setting_hold_no_preset_row() {
    // A preset row writes controls, so it never follows the app's settings either:
    // a control it alone shows would vanish with the setting's other option.
    let look = Row::Preset {
        preset: "look",
        style: ChoiceStyle::List,
    };
    let definition = ProcessingDefinition {
        tool: ToolDefinition {
            before: Box::leak(Box::new([
                Row::Setting(CHART),
                when_chart(&["passport"], &[look]),
            ])),
            ..PAGE.tool
        },
        preset_rows: &[PresetRow {
            id: "look",
            options: &["soft"],
            controls: &["amount"],
            pickers: &[],
        }],
        ..PAGE
    };
    assert_eq!(
        definition.check(),
        Err(DefinitionError::SettingCondition("chart"))
    );
}

#[test]
fn a_preset_row_writes_controls_the_tool_has_and_is_in_one_row_at_most() {
    const AMOUNT: Row = Row::Slider(Slider::new("amount"));
    const LOOK: Row = Row::Preset {
        preset: "look",
        style: ChoiceStyle::List,
    };
    let with = |presets: &'static [PresetRow], before: &'static [Row]| {
        ProcessingDefinition {
            tool: ToolDefinition {
                before,
                ..PAGE.tool
            },
            preset_rows: presets,
            ..PAGE
        }
        .check()
    };
    let look = |options: &'static [&'static str], controls: &'static [&'static str]| {
        let preset = PresetRow {
            id: "look",
            options,
            controls,
            pickers: &[],
        };
        with(Box::leak(Box::new([preset])), &[LOOK, AMOUNT])
    };
    assert_eq!(
        look(&["soft", "crisp"], &["amount", "detail", "mode"]),
        Ok(())
    );
    // In no row, as darktable's presets in the presets menu will be (Phase 3).
    let presets = &[PresetRow {
        id: "look",
        options: &["soft"],
        controls: &["amount"],
        pickers: &[],
    }];
    assert_eq!(with(presets, &[AMOUNT]), Ok(()));
    // A control in no row of its own shows through a preset row that writes it, once
    // the row is placed, as White balance's `preset` shows through Settings.
    assert_eq!(with(presets, &[LOOK]), Ok(()));
    assert_eq!(
        with(presets, &[]),
        Err(DefinitionError::Rows {
            control: "amount",
            rows: 0
        })
    );
    assert_eq!(
        with(presets, &[LOOK, AMOUNT, LOOK]),
        Err(DefinitionError::PresetRows {
            preset: "look",
            rows: 2
        })
    );
    assert_eq!(
        with(&[], &[LOOK, AMOUNT]),
        Err(DefinitionError::UnknownPreset("look"))
    );
    // A list: segments draw neither Custom nor an option the photo cannot have.
    let segmented = Row::Preset {
        preset: "look",
        style: ChoiceStyle::Segmented,
    };
    assert_eq!(
        with(presets, Box::leak(Box::new([segmented, AMOUNT]))),
        Err(DefinitionError::SegmentedPreset("look"))
    );
    // Its controls are the tool's, each once.
    for controls in [&[][..], &["amount", "missing"], &["amount", "amount"]] {
        assert_eq!(
            look(&["soft"], controls),
            Err(DefinitionError::PresetControls("look")),
            "{controls:?}"
        );
    }
    for options in [&[][..], &["soft", "soft"], &["Soft"]] {
        assert_eq!(
            look(options, &["amount"]),
            Err(DefinitionError::PresetOptions("look")),
            "{options:?}"
        );
    }
    // Its id is unique together with the controls'.
    let named = |id| PresetRow {
        id,
        options: &["soft"],
        controls: &["amount"],
        pickers: &[],
    };
    let twice = Box::leak(Box::new([named("look"), named("look")]));
    assert_eq!(
        with(twice, &[AMOUNT]),
        Err(DefinitionError::DuplicatePreset("look"))
    );
    let detail = Box::leak(Box::new([named("detail")]));
    assert_eq!(
        with(detail, &[AMOUNT]),
        Err(DefinitionError::DuplicatePreset("detail"))
    );
    let words = Box::leak(Box::new([named("Look")]));
    assert_eq!(with(words, &[AMOUNT]), Err(DefinitionError::Id("Look")));
}

/// A coordinate from −1 to 2.
const fn coordinate(id: &'static str) -> Coordinate {
    Coordinate {
        id,
        min: -1.0,
        max: 2.0,
        step: 0.01,
        unit: None,
    }
}

/// A view of detail and contrast, as their total and their balance.
static TONE: View = View {
    id: "tone",
    controls: &["detail", "contrast"],
    coordinates: &[coordinate("total"), coordinate("balance")],
};

const AMOUNT: Row = Row::Slider(Slider::new("amount"));
const TOTAL: Row = Row::Slider(Slider::new("total"));
const BALANCE: Row = Row::Slider(Slider::new("balance"));

/// [`PAGE`] with these views and these rows before every tab's.
fn viewed(views: Vec<View>, before: &[Row]) -> Result<(), DefinitionError> {
    ProcessingDefinition {
        tool: ToolDefinition {
            before: Box::leak(before.to_vec().into_boxed_slice()),
            ..PAGE.tool
        },
        views: Box::leak(views.into_boxed_slice()),
        ..PAGE
    }
    .check()
}

fn tone() -> Vec<View> {
    vec![View { ..TONE }]
}

#[test]
fn a_view_covers_number_controls_each_once_with_a_coordinate_for_each_or_fewer() {
    assert_eq!(viewed(tone(), &[AMOUNT, TOTAL, BALANCE]), Ok(()));
    // Fewer coordinates than controls, a model of them that drops a scale, as White
    // balance's temperature and tint of three coefficients (decision 27); none, never.
    let model = View {
        controls: &["detail", "contrast", "amount"],
        ..TONE
    };
    assert_eq!(viewed(vec![model], &[AMOUNT, TOTAL, BALANCE]), Ok(()));
    let none = View {
        coordinates: &[],
        ..TONE
    };
    assert_eq!(
        viewed(vec![none], &[AMOUNT]),
        Err(DefinitionError::ViewCoordinates("tone"))
    );
    for controls in [
        &[][..],
        &["detail", "detail"],
        &["detail", "mode"],
        &["detail", "missing"],
    ] {
        let view = View { controls, ..TONE };
        assert_eq!(
            viewed(vec![view], &[AMOUNT]),
            Err(DefinitionError::ViewControls("tone")),
            "{controls:?}"
        );
    }
    let one = View {
        controls: &["detail"],
        ..TONE
    };
    assert_eq!(
        viewed(vec![one], &[AMOUNT]),
        Err(DefinitionError::ViewCoordinates("tone"))
    );
    // Views have ids of their own.
    let named = |id| View { id, ..TONE };
    assert_eq!(
        viewed(vec![named("Tone")], &[AMOUNT]),
        Err(DefinitionError::Id("Tone"))
    );
    let other = View {
        coordinates: Box::leak(Box::new([coordinate("lift"), coordinate("gain")])),
        ..TONE
    };
    assert_eq!(
        viewed(vec![named("tone"), other], &[AMOUNT]),
        Err(DefinitionError::DuplicateView("tone"))
    );
}

#[test]
fn a_coordinate_has_an_id_of_its_own_a_range_and_one_slider_row_at_most() {
    // In no row, as a view a panel does not draw yet.
    assert_eq!(viewed(tone(), &[AMOUNT]), Ok(()));
    assert_eq!(
        viewed(tone(), &[AMOUNT, TOTAL, BALANCE, TOTAL]),
        Err(DefinitionError::CoordinateRows {
            coordinate: "total",
            rows: 2
        })
    );
    let toggle = Row::Toggle {
        control: "total",
        end: &[],
    };
    assert_eq!(
        viewed(tone(), &[AMOUNT, toggle]),
        Err(DefinitionError::Row("total"))
    );
    // Unique among the controls, the preset rows and the other coordinates.
    let with = |coordinates: [Coordinate; 2]| {
        ProcessingDefinition {
            views: Box::leak(Box::new([View {
                coordinates: Box::leak(Box::new(coordinates)),
                ..TONE
            }])),
            preset_rows: &[PresetRow {
                id: "look",
                options: &["soft"],
                controls: &["amount"],
                pickers: &[],
            }],
            ..PAGE
        }
        .check()
    };
    for (coordinates, twice) in [
        ([coordinate("detail"), coordinate("balance")], "detail"),
        ([coordinate("look"), coordinate("balance")], "look"),
        ([coordinate("total"), coordinate("total")], "total"),
    ] {
        assert_eq!(
            with(coordinates),
            Err(DefinitionError::DuplicateCoordinate(twice))
        );
    }
    assert_eq!(
        with([coordinate("Total"), coordinate("balance")]),
        Err(DefinitionError::Id("Total"))
    );
    let backwards = Coordinate {
        min: 2.0,
        max: -1.0,
        ..coordinate("total")
    };
    assert_eq!(
        with([backwards, coordinate("balance")]),
        Err(DefinitionError::Range("total"))
    );
}

#[test]
fn a_control_in_no_row_of_its_own_shows_through_a_view_covering_it() {
    let percent = || View {
        id: "percent",
        controls: &["amount"],
        coordinates: Box::leak(Box::new([coordinate("amount_percent")])),
    };
    let shown = Row::Slider(Slider::new("amount_percent"));
    assert_eq!(viewed(vec![percent()], &[shown]), Ok(()));
    // Its view's coordinate in no row, or only a view not covering it in one: it shows
    // nowhere.
    let nowhere = Err(DefinitionError::Rows {
        control: "amount",
        rows: 0,
    });
    assert_eq!(viewed(vec![percent()], &[]), nowhere);
    assert_eq!(viewed(tone(), &[TOTAL]), nowhere);
}

#[test]
fn two_views_may_cover_the_same_controls() {
    // As White balance shows its light, x and y, as temperature and tint and as hue
    // and chroma.
    let lift = || View {
        id: "lift",
        coordinates: Box::leak(Box::new([coordinate("lift"), coordinate("gain")])),
        ..TONE
    };
    let rows = [
        AMOUNT,
        TOTAL,
        BALANCE,
        Row::Slider(Slider::new("lift")),
        Row::Slider(Slider::new("gain")),
    ];
    assert_eq!(viewed(vec![View { ..TONE }, lift()], &rows), Ok(()));
    // A control in no row of its own, covered by two views, one of them in no row.
    let percent = |id, named| View {
        id,
        controls: &["amount"],
        coordinates: Box::leak(Box::new([coordinate(named)])),
    };
    let views = vec![percent("hidden", "fraction"), percent("shown", "percent")];
    let shown = Row::Slider(Slider::new("percent"));
    assert_eq!(viewed(views, &[shown]), Ok(()));
}

#[test]
fn a_coordinate_takes_numbers_in_its_range() {
    let total = coordinate("total");
    assert_eq!(total.check(&ControlValue::Number(2.0)), Ok(2.0));
    assert!(matches!(
        total.check(&ControlValue::Number(2.01)),
        Err(ControlError::OutOfRange {
            control: "total",
            ..
        })
    ));
    assert!(total.check(&ControlValue::Number(f32::NAN)).is_err());
    assert!(matches!(
        total.check(&ControlValue::Bool(true)),
        Err(ControlError::WrongKind {
            control: "total",
            ..
        })
    ));
}

#[test]
fn an_unported_option_is_never_the_default_and_never_segments() {
    let mode = |default, unported| {
        let controls: Vec<Control> = PAGE_CONTROLS
            .iter()
            .map(|control| match control.kind {
                ControlKind::Choice { options, .. } => Control {
                    kind: ControlKind::Choice {
                        options,
                        default,
                        unported,
                    },
                    ..*control
                },
                _ => Control { ..*control },
            })
            .collect();
        ProcessingDefinition {
            controls: Box::leak(controls.into_boxed_slice()),
            ..PAGE
        }
        .check()
    };
    assert_eq!(mode(1, &["neural"]), Ok(()));
    assert_eq!(mode(2, &["neural"]), Err(DefinitionError::Unported("mode")));
    assert_eq!(mode(0, &["guided"]), Err(DefinitionError::Unported("mode")));
    let segments = [Row::Choice {
        control: "mode",
        style: ChoiceStyle::Segmented,
        end: &[],
    }];
    let rows: Vec<Row> = segments
        .into_iter()
        .chain(with_mode(PER_MODE)[1..].iter().cloned())
        .collect();
    assert_eq!(
        page(Box::leak(rows.into_boxed_slice())).check(),
        Err(DefinitionError::Segmented("mode"))
    );
}

#[test]
fn an_unported_option_is_refused_as_a_value() {
    let mode = PAGE.control("mode").unwrap();
    assert_eq!(mode.check(&ControlValue::Choice(1)), Ok(()));
    let unported = ControlError::Unported {
        control: "mode",
        option: "neural",
    };
    assert_eq!(mode.check(&ControlValue::Choice(2)), Err(unported.clone()));
    // Whether typed, as the CLI takes it, or read from an edit.
    let typed = mode.parse("neural").unwrap();
    assert_eq!(mode.check(&typed), Err(unported.clone()));
    assert_eq!(mode.clamp(ControlValue::Choice(2)), Err(unported));
}

#[test]
fn a_control_not_ported_takes_only_its_default() {
    let unported = |kind| Control {
        id: "hold",
        kind,
        unit: None,
        unported: true,
    };
    let refused = ControlError::NotPorted { control: "hold" };
    let not_ported = Err(refused.clone());
    let level = unported(ControlKind::Number {
        min: -18.0,
        max: 18.0,
        step: 0.1,
        default: -4.0,
    });
    assert_eq!(level.check(&ControlValue::Number(-4.0)), Ok(()));
    assert_eq!(level.check(&ControlValue::Number(-3.9)), not_ported);
    // Whether typed, as the CLI takes it, or read from an edit, clamped first.
    assert_eq!(level.check(&level.parse("0").unwrap()), not_ported);
    assert_eq!(level.clamp(ControlValue::Number(40.0)), Err(refused));
    // Its kind still comes first.
    assert!(matches!(
        level.check(&ControlValue::Bool(true)),
        Err(ControlError::WrongKind { .. })
    ));
    let toggle = unported(ControlKind::Bool { default: false });
    assert_eq!(toggle.check(&ControlValue::Bool(false)), Ok(()));
    assert_eq!(toggle.check(&ControlValue::Bool(true)), not_ported);
}

#[test]
fn a_mode_s_rows_show_for_the_values_it_names() {
    let mode = PAGE.control("mode").unwrap();
    let laplacian = ControlValue::Choice(1);
    assert!(mode.is_one_of(&laplacian, &["laplacian", "neural"]));
    assert!(!mode.is_one_of(&laplacian, &["bilateral"]));
    let smooth = PAGE.control("smooth").unwrap();
    assert!(smooth.is_one_of(&ControlValue::Bool(true), &["true"]));
    assert!(!smooth.is_one_of(&ControlValue::Bool(false), &["true"]));
}

#[test]
fn a_control_in_no_row_or_two_or_the_wrong_one_is_refused() {
    static TWICE: &[Row] = &[
        Row::Slider(Slider::new("exposure")),
        Row::Slider(Slider::new("exposure")),
    ];
    static WRONG: &[Row] = &[Row::Toggle {
        control: "exposure",
        end: &[],
    }];
    let with = |rows: &'static [Row]| ProcessingDefinition {
        tool: ToolDefinition {
            id: "look",
            tabs: Box::leak(Box::new([Tab { id: None, rows }])),
            before: &[],
            after: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            toolbar: &[],
            cursors: &[],
            lives: Lives::ToolsPanel,
        },
        version: 1,
        layers: true,
        auto: false,
        switched: false,
        always_on: false,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        controls: &CONTROLS[..1],
        preset_rows: &[],
        views: &[],
        pickers: &[],
        facts: None,
    };
    assert_eq!(
        with(TWICE).check(),
        Err(DefinitionError::Rows {
            control: "exposure",
            rows: 2
        })
    );
    assert_eq!(
        with(&[]).check(),
        Err(DefinitionError::Rows {
            control: "exposure",
            rows: 0
        })
    );
    assert_eq!(with(WRONG).check(), Err(DefinitionError::Row("exposure")));
    assert_eq!(with(&ROWS[..1]).check(), Ok(()), "one control, one slider");
}

#[test]
fn only_the_band_graphs_are_a_second_view_of_number_controls() {
    // As the tone equalizer's graph over its bands' sliders: one equalizer besides
    // a control's own row, never two; or the widget alone; and only over numbers. The
    // colour equalizer's hue curve likewise.
    static VIEWED: &[Row] = &[
        Row::Slider(Slider::new("exposure")),
        Row::Custom {
            widget: Widget::Equalizer,
            controls: &["exposure"],
        },
    ];
    static ALONE: &[Row] = &[Row::Custom {
        widget: Widget::Equalizer,
        controls: &["exposure"],
    }];
    static TWICE: &[Row] = &[
        Row::Slider(Slider::new("exposure")),
        Row::Custom {
            widget: Widget::Equalizer,
            controls: &["exposure"],
        },
        Row::Custom {
            widget: Widget::Equalizer,
            controls: &["exposure"],
        },
    ];
    static OF_A_CHOICE: &[Row] = &[
        Row::Choice {
            control: "mode",
            style: ChoiceStyle::List,
            end: &[],
        },
        Row::Custom {
            widget: Widget::Equalizer,
            controls: &["mode"],
        },
    ];
    let with = |controls: &'static [Control], rows: &'static [Row]| ProcessingDefinition {
        tool: ToolDefinition {
            id: "look",
            tabs: Box::leak(Box::new([Tab { id: None, rows }])),
            before: &[],
            after: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            toolbar: &[],
            cursors: &[],
            lives: Lives::ToolsPanel,
        },
        version: 1,
        layers: true,
        auto: false,
        switched: false,
        always_on: false,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        controls,
        preset_rows: &[],
        views: &[],
        pickers: &[],
        facts: None,
    };
    assert_eq!(with(&CONTROLS[..1], VIEWED).check(), Ok(()));
    assert_eq!(with(&CONTROLS[..1], ALONE).check(), Ok(()));
    assert_eq!(
        with(&CONTROLS[..1], TWICE).check(),
        Err(DefinitionError::Rows {
            control: "exposure",
            rows: 3
        })
    );
    assert_eq!(
        with(&CONTROLS[1..2], OF_A_CHOICE).check(),
        Err(DefinitionError::Row("mode"))
    );
    static HUE_VIEWED: &[Row] = &[
        Row::Slider(Slider::new("exposure")),
        Row::Custom {
            widget: Widget::HueCurve,
            controls: &["exposure"],
        },
    ];
    static HUE_OF_A_CHOICE: &[Row] = &[
        Row::Choice {
            control: "mode",
            style: ChoiceStyle::List,
            end: &[],
        },
        Row::Custom {
            widget: Widget::HueCurve,
            controls: &["mode"],
        },
    ];
    assert_eq!(with(&CONTROLS[..1], HUE_VIEWED).check(), Ok(()));
    assert_eq!(
        with(&CONTROLS[1..2], HUE_OF_A_CHOICE).check(),
        Err(DefinitionError::Row("mode"))
    );
    // No other widget is a second row: a curve beside its control's own row is two.
    static CURVE_TOO: &[Row] = &[
        Row::Slider(Slider::new("exposure")),
        Row::Custom {
            widget: Widget::Curve,
            controls: &["exposure"],
        },
    ];
    assert_eq!(
        with(&CONTROLS[..1], CURVE_TOO).check(),
        Err(DefinitionError::Rows {
            control: "exposure",
            rows: 2
        })
    );
}

#[test]
fn ids_are_snake_case() {
    for id in ["exposure", "white_balance", "zone_3"] {
        assert!(is_id(id), "{id}");
    }
    for id in ["", "Exposure", "white-balance", "_x", "x_", "a__b", "3d"] {
        assert!(!is_id(id), "{id}");
    }
}

#[test]
fn values_out_of_range_or_of_another_kind_are_refused() {
    let exposure = control("exposure");
    assert!(exposure.check(&ControlValue::Number(4.0)).is_ok());
    assert!(matches!(
        exposure.check(&ControlValue::Number(4.01)),
        Err(ControlError::OutOfRange { .. })
    ));
    assert!(exposure.check(&ControlValue::Number(f32::NAN)).is_err());
    assert!(matches!(
        exposure.check(&ControlValue::Bool(true)),
        Err(ControlError::WrongKind { .. })
    ));
    assert!(control("mode").check(&ControlValue::Choice(2)).is_err());
    let curve = control("curve");
    let full: Vec<[f32; 2]> = (1..=MAX_POINTS).map(|k| [k as f32 * 0.05, 0.5]).collect();
    let mut over = full.clone();
    over.push([0.97, 0.5]);
    // The ends are the curve's: a point at either, or closer to one than the gap.
    for points in [
        vec![[0.0, 0.0]],
        vec![[1.0, 1.0]],
        vec![[0.002, 0.5]],
        vec![[0.998, 0.5]],
        vec![[0.5, 0.0], [0.4, 1.0]],
        vec![[0.5, 1.5]],
        vec![[0.5, 0.5], [0.502, 0.5]],
        over,
    ] {
        assert!(
            curve.check(&ControlValue::Points(points.clone())).is_err(),
            "{points:?}"
        );
    }
    for points in [Vec::new(), vec![[0.0025, 0.0]], vec![[0.5, 0.5]], full] {
        assert!(
            curve.check(&ControlValue::Points(points.clone())).is_ok(),
            "{points:?}"
        );
    }
}

#[test]
fn text_reads_back_exactly() {
    for (id, value) in [
        ("exposure", ControlValue::Number(0.1 + 0.2)),
        ("exposure", ControlValue::Number(-2.999_999_8)),
        ("mode", ControlValue::Choice(1)),
        ("preserve", ControlValue::Bool(false)),
        (
            "curve",
            ControlValue::Points(vec![[0.25, 0.2], [0.75, 0.8]]),
        ),
        ("curve", ControlValue::Points(Vec::new())),
    ] {
        let control = control(id);
        let text = control.text(&value);
        assert_eq!(control.parse(&text), Ok(value), "{id}: {text}");
    }
    assert_eq!(control("mode").text(&ControlValue::Choice(1)), "hard");
    assert_eq!(control("mode").parse("1"), Ok(ControlValue::Choice(1)));
    assert_eq!(
        control("curve").text(&ControlValue::Points(vec![[0.0, 0.0], [0.5, 0.25]])),
        "0,0 0.5,0.25"
    );
    assert!(control("curve").parse("0,0 0.5").is_err());
    assert!(control("mode").parse("medium").is_err());
}

#[test]
fn a_saved_value_out_of_range_is_clamped() {
    let exposure = control("exposure");
    assert_eq!(
        exposure.clamp(ControlValue::Number(9.0)),
        Ok(ControlValue::Number(4.0))
    );
    assert!(exposure.clamp(ControlValue::Number(f32::NAN)).is_err());
    assert_eq!(
        control("curve").clamp(ControlValue::Points(vec![[0.25, -0.1], [0.75, 1.2]])),
        Ok(ControlValue::Points(vec![[0.25, 0.0], [0.75, 1.0]]))
    );
    // A point brought onto an end is still refused.
    assert!(
        control("curve")
            .clamp(ControlValue::Points(vec![[-0.1, 0.0]]))
            .is_err()
    );
    assert!(control("mode").clamp(ControlValue::Choice(5)).is_err());
}
