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
    ActionEnd, ActionRef, AdjustDef, AutoAdjust, ButtonIcon, ChoiceStyle, ComputeEnd, Computed,
    ComputedRead, Control, ControlKind, Coordinate, Curve, Cut, DefinitionError, End, Excluded,
    Face, Fact, Field, FieldList, FieldOf, Fields, Followed, Gesture, Group, GroupKind, HandBack,
    LineStart, Lives, MenuEntry, MenuItem, ModeEnd, OpensIn, OperationReadout, Picker, Place,
    PresetLayout, PresetRow, ProcessingDefinition, ReadoutDef, Reset, Rewrite, Row,
    SHOW_AS_SLIDERS, Section, Separator, SettingRow, ShortcutDef, ShowAsTab, Slider, Tab,
    TemperatureScale, ToolDefinition, Track, Unit, View, ViewEnd, Widget, is_id,
};
use crate::testing::definition::{
    CHART, CONTRAST, CONTROLS, DEFINITION, FINE_TUNING, HIGHLIGHTS, LEVEL, MODE, PAGE,
    PAGE_CONTROLS, ROWS, action, action_line, button, coordinate, group, group_ending, line, page,
    page_ending, with_mode,
};
use crate::values::ControlValue;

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

#[test]
fn a_definition_holds_together() {
    DEFINITION.check().unwrap();
    assert_eq!(
        DEFINITION.defaults().get("curve"),
        Some(&ControlValue::Points(vec![[0.0, 0.0], [1.0, 1.0]]))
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

/// A control an instance's tabs share has a row on each of them, one shown at a time
/// (decision 140): on two tabs, or after the tabs while each of two is chosen.
#[test]
fn a_control_has_a_row_on_each_tab_that_shares_it() {
    const DETAIL: Row = Row::Slider(Slider::new("detail"));
    let on_both = page(&[]);
    let on_both = ProcessingDefinition {
        tool: ToolDefinition {
            tabs: Box::leak(Box::new([
                Tab {
                    id: Some("main"),
                    rows: Box::leak(Box::new([
                        MODE,
                        DETAIL,
                        PER_MODE[0].clone(),
                        PER_MODE[1].clone(),
                    ])),
                },
                Tab {
                    id: Some("fine"),
                    rows: &[FINE_TUNING, DETAIL],
                },
            ])),
            ..on_both.tool
        },
        ..on_both
    };
    assert_eq!(on_both.check(), Ok(()));
    const AFTER: &[Row] = &[
        Row::Toggle {
            control: "mask",
            end: &[],
        },
        Row::WhenTab {
            tab: "main",
            rows: &[DETAIL],
        },
        Row::WhenTab {
            tab: "fine",
            rows: &[DETAIL],
        },
    ];
    let after = page(Box::leak(Box::new([
        MODE,
        PER_MODE[0].clone(),
        PER_MODE[1].clone(),
    ])));
    let after = ProcessingDefinition {
        tool: ToolDefinition {
            after: AFTER,
            ..after.tool
        },
        ..after
    };
    assert_eq!(after.check(), Ok(()));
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
            ..Group::NONE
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

#[test]
fn a_slider_s_hard_range_lies_in_order_inside_its_range_and_its_soft_range_inside_it() {
    // `contrast` holds 0 to 1.
    let check = |hard: (f32, f32), soft: Option<(f32, f32)>| {
        let slider = Slider::new("contrast").hard(hard.0, hard.1);
        let slider = match soft {
            Some((min, max)) => slider.soft(min, max),
            None => slider,
        };
        let rows: &'static [Row] = Box::leak(Box::new([Row::Slider(slider)]));
        page(with_mode(rows)).check()
    };
    assert_eq!(check((0.0, 0.5), None), Ok(()));
    assert_eq!(check((0.0, 1.0), None), Ok(()), "the whole range");
    assert_eq!(check((0.0, 0.5), Some((0.1, 0.4))), Ok(()));
    for hard in [
        (0.5, 0.5),
        (0.5, 0.2),
        (-0.1, 0.5),
        (0.5, 1.5),
        (0.0, f32::NAN),
    ] {
        assert_eq!(
            check(hard, None),
            Err(DefinitionError::SoftRange("contrast")),
            "{hard:?}"
        );
    }
    // Its soft range inside the hard range, not only inside the control's.
    assert_eq!(
        check((0.0, 0.5), Some((0.2, 0.8))),
        Err(DefinitionError::SoftRange("contrast"))
    );
}

/// A chroma track is coloured by a hue of the tool's: a number in degrees, as Colour
/// balance's wheels' Hue.
#[test]
fn a_chroma_track_follows_a_hue_of_the_tool_s_in_degrees() {
    let chroma = |hue| {
        let rows: &'static [Row] = Box::leak(Box::new([
            Row::Slider(Slider::new("contrast").track(Track::Chroma { hue })),
            Row::Slider(Slider::new("hue")),
            Row::Slider(Slider::new("ev")),
        ]));
        let mut controls: Vec<Control> = PAGE_CONTROLS.iter().map(|c| Control { ..*c }).collect();
        controls.push(Control::number(
            "hue",
            (0.0, 360.0),
            1.0,
            0.0,
            Some(Unit::Degrees),
        ));
        controls.push(Control::number("ev", (-1.0, 1.0), 0.1, 0.0, Some(Unit::Ev)));
        ProcessingDefinition {
            controls: Box::leak(controls.into_boxed_slice()),
            ..page(with_mode(rows))
        }
        .check()
    };
    assert_eq!(chroma("hue"), Ok(()));
    // No control of the tool's, a number in another unit, and a choice.
    for hue in ["colour", "ev", "mode"] {
        assert_eq!(
            chroma(hue),
            Err(DefinitionError::TrackHue("contrast")),
            "{hue}"
        );
    }
}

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
        ..Group::NONE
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

/// ⋯'s Temperature Scale names three actions only a tool with a slider on the scale has,
/// and a button cannot take their ids.
#[test]
fn the_temperature_scale_is_a_menu_only_a_tool_with_a_temperature_slider_has() {
    static MENU: &[MenuItem] = &[TemperatureScale::MENU];
    let with = |rows: &[Row]| {
        let page = page(with_mode(rows));
        ProcessingDefinition {
            tool: ToolDefinition {
                menus: MENU,
                ..page.tool
            },
            ..page
        }
    };
    let on_the_scale = Row::Slider(Slider::new("contrast").curve(Curve::Temperature));
    assert_eq!(with(std::slice::from_ref(&on_the_scale)).check(), Ok(()));
    assert!(with(std::slice::from_ref(&on_the_scale)).has_temperature_scale());
    let plain = [Row::Slider(Slider::new("contrast"))];
    assert!(!with(&plain).has_temperature_scale());
    assert_eq!(
        with(&plain).check(),
        Err(DefinitionError::UnknownMenuAction("two_part"))
    );
    for id in TemperatureScale::IDS {
        let buttons = Row::Line {
            start: LineStart::Control("contrast"),
            readouts: &[],
            end: Box::leak(Box::new([button(id)])),
        };
        assert_eq!(
            with(&[on_the_scale.clone(), buttons]).check(),
            Err(DefinitionError::ReservedAction(id))
        );
    }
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
        readouts: &[],
        end: Box::leak(Box::new([button("auto_tune")])),
    };
    assert_eq!(buttons.controls(), ["contrast"]);
    // `tabs` is the tool's tabs' action and `auto_adjust` its wand's (decision 143), never
    // an end item's.
    for (reserved, id) in [
        ([action_line!("tabs")], "tabs"),
        ([action_line!("auto_adjust")], "auto_adjust"),
    ] {
        assert_eq!(
            page(with_mode(&reserved)).check(),
            Err(DefinitionError::ReservedAction(id))
        );
    }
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
        mode: None,
    };
    let row = |start, readout| Row::Line {
        start,
        readouts: Box::leak(Box::new([readout])),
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
        readouts: &[CCT],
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

/// An auto adjust that picks reads one of the tool's own pickers (decision 143): one it
/// declares holds, one it lacks, or another tool's of the same id but other flags, is
/// refused, and its words are the wand's.
#[test]
fn an_auto_adjust_picks_with_a_picker_of_the_tool_s() {
    static OTHER: Picker = Picker {
        output: true,
        ..LEVEL
    };
    static PICKERS: [Picker; 1] = [LEVEL];
    const CONTRAST_SLIDER: Row = Row::Slider(Slider::new("contrast"));
    let quad: &'static [Row] = with_mode(&[
        Row::Setting(CHART),
        Row::Slider(Slider::new("contrast").end(End::Picker("level"))),
    ]);
    let adjusting =
        |pickers: &'static [Picker], rows, picker: &'static Picker| ProcessingDefinition {
            pickers,
            auto_adjust: Some(AutoAdjust::Pick(picker)),
            auto_adjust_excludes: &[],
            ..page(rows)
        };
    let holds = adjusting(&PICKERS, quad, &PICKERS[0]);
    assert_eq!(holds.check(), Ok(()));
    let ids = crate::messages::of(&holds);
    assert!(
        ids.iter().any(|id| id == "tool-page-auto_adjust"),
        "{ids:?}"
    );
    assert_eq!(
        adjusting(&[], with_mode(&[CONTRAST_SLIDER]), &PICKERS[0]).check(),
        Err(DefinitionError::AutoAdjustPicker("level"))
    );
    assert_eq!(
        adjusting(&PICKERS, quad, &OTHER).check(),
        Err(DefinitionError::AutoAdjustPicker("level"))
    );
    // A tool with none has no words for it.
    let none = crate::messages::of(&ProcessingDefinition {
        pickers: &PICKERS,
        ..page(quad)
    });
    assert!(
        !none.iter().any(|id| id.ends_with("-auto_adjust")),
        "{none:?}"
    );
}

/// An auto adjust that computes reads a readout of the tool's and is a compute's id, never
/// the wand's own (decision 147); its compute is one the tool runs ([`ProcessingDefinition::computes`]).
#[test]
fn an_auto_adjust_computes_from_a_readout_under_an_id_of_its_own() {
    static READOUTS: [OperationReadout; 1] = [OperationReadout {
        id: "histogram",
        operation: "sigmoid",
    }];
    let rows = with_mode(&[Row::Slider(Slider::new("contrast"))]);
    let computing = |readouts: &'static [OperationReadout], id| ProcessingDefinition {
        readouts,
        auto_adjust: Some(AutoAdjust::Compute(id)),
        auto_adjust_excludes: &[],
        ..page(rows)
    };
    let holds = computing(&READOUTS, "meter");
    assert_eq!(holds.check(), Ok(()));
    assert_eq!(holds.computes().collect::<Vec<_>>(), ["meter"]);
    // Placed by the tool's own operation, not its readout's (decision 156).
    let owns = [crate::Owned::new("channelmixerrgb", "illuminant")];
    assert_eq!(
        holds.auto_adjust.unwrap().operation(&owns),
        Some("channelmixerrgb")
    );
    assert_eq!(
        computing(&[], "meter").check(),
        Err(DefinitionError::AutoAdjustCompute("meter"))
    );
    assert_eq!(
        computing(&READOUTS, crate::definition::AUTO_ADJUST).check(),
        Err(DefinitionError::ReservedAction(
            crate::definition::AUTO_ADJUST
        ))
    );
    // Owning no parameter, it places the tool nowhere.
    assert_eq!(holds.auto_adjust.unwrap().operation(&[]), None);
}

/// An auto adjust excludes other tools, each named once by its id, and hands back with a
/// control, option and reason that are ids, whether it picks or computes (decisions 143
/// and 156); a tool with no auto adjust excludes none.
#[test]
fn an_auto_adjust_excludes_other_tools_and_hands_back_only_where_it_picks() {
    static PICKERS: [Picker; 1] = [LEVEL];
    let quad: &'static [Row] = with_mode(&[
        Row::Setting(CHART),
        Row::Slider(Slider::new("contrast").end(End::Picker("level"))),
    ]);
    let back = |control, option, ends| {
        Some(HandBack {
            control,
            option,
            ends,
        })
    };
    let excluding = |auto_adjust, excludes: Vec<Excluded>| ProcessingDefinition {
        pickers: &PICKERS,
        auto_adjust,
        auto_adjust_excludes: Box::leak(excludes.into_boxed_slice()),
        ..page(quad)
    };
    let picks = Some(AutoAdjust::Pick(&PICKERS[0]));
    let other = |hand_back| Excluded {
        tool: "other",
        hand_back,
    };
    let holds = excluding(
        picks,
        vec![other(back("light", "from_page", "handed_over"))],
    );
    assert_eq!(holds.check(), Ok(()));
    assert!(holds.excludes("other") && !holds.excludes("page"));
    // A compute hands back too (decision 156).
    static READOUTS: [OperationReadout; 1] = [OperationReadout {
        id: "histogram",
        operation: "sigmoid",
    }];
    let computes = ProcessingDefinition {
        readouts: &READOUTS,
        ..excluding(
            Some(AutoAdjust::Compute("meter")),
            vec![other(back("light", "from_page", "handed_over"))],
        )
    };
    assert_eq!(computes.check(), Ok(()));
    let named = |tool| Excluded {
        tool,
        hand_back: None,
    };
    let refused = [
        // Itself, an id that is none, or one named twice.
        (
            picks,
            vec![named("page")],
            DefinitionError::AutoAdjustExcludes("page"),
        ),
        (
            picks,
            vec![named("Other")],
            DefinitionError::AutoAdjustExcludes("Other"),
        ),
        (
            picks,
            vec![named("other"), other(None)],
            DefinitionError::AutoAdjustExcludes("other"),
        ),
        // A tool with no auto adjust.
        (
            None,
            vec![named("other")],
            DefinitionError::AutoAdjustExcludes("other"),
        ),
        // A hand-back's control, option or reason no id.
        (
            picks,
            vec![other(back("Light", "from_page", "handed_over"))],
            DefinitionError::AutoAdjustHandBack("other"),
        ),
        (
            picks,
            vec![other(back("light", "from page", "handed_over"))],
            DefinitionError::AutoAdjustHandBack("other"),
        ),
        (
            picks,
            vec![other(back("light", "from_page", ""))],
            DefinitionError::AutoAdjustHandBack("other"),
        ),
    ];
    for (auto_adjust, excludes, error) in refused {
        assert_eq!(excluding(auto_adjust, excludes).check(), Err(error));
    }
}

/// The hand-back its auto adjust writes first where its picker is unavailable for a
/// reason: the one whose reason it is, none for another reason or none at all.
#[test]
fn a_hand_back_is_the_one_for_the_picker_s_reason() {
    static PICKERS: [Picker; 1] = [LEVEL];
    const BACK: HandBack = HandBack {
        control: "light",
        option: "from_page",
        ends: "handed_over",
    };
    let definition = ProcessingDefinition {
        pickers: &PICKERS,
        auto_adjust: Some(AutoAdjust::Pick(&PICKERS[0])),
        auto_adjust_excludes: &[
            Excluded {
                tool: "first",
                hand_back: None,
            },
            Excluded {
                tool: "second",
                hand_back: Some(BACK),
            },
        ],
        ..page(&[])
    };
    assert_eq!(
        definition.hand_back(Some("handed_over")),
        Some(("second", &BACK))
    );
    assert_eq!(definition.hand_back(Some("monochrome")), None);
    assert_eq!(definition.hand_back(None), None);
}

#[test]
fn a_picker_is_in_exactly_one_row_a_slider_s_end_or_a_line() {
    const CONTRAST: Row = Row::Slider(Slider::new("contrast"));
    const QUAD: Row = Row::Slider(Slider::new("contrast").end(End::Picker("level")));
    assert!(QUAD.pickers().eq(["level"]));
    assert_eq!(picking(&[LEVEL], &[QUAD]), Ok(()));
    let buttons = |start, pickers: &[&'static str]| Row::Line {
        start,
        readouts: &[],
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
        ..Group::NONE
    });
    assert_eq!(
        picking(&[LEVEL], &[label, row]),
        Err(DefinitionError::DuplicateGroup("auto_tune"))
    );
}

/// A one-shot picker (`Picker::once`) is a line's end item, an icon or a text, as an
/// action's face, never a slider's quad nor an icon of each of two states.
#[test]
fn a_one_shot_picker_is_a_line_s_icon_or_text() {
    let line = |end: &'static [End]| Row::Line {
        start: LineStart::None,
        readouts: &[],
        end,
    };
    const CONTRAST: Row = Row::Slider(Slider::new("contrast"));
    let once = |face| Picker {
        once: Some(face),
        icon: None,
        ..LEVEL
    };
    let alone = line(&[End::Picker("level")]);
    for face in [Face::Text, Face::Icon(ButtonIcon::Camera)] {
        assert_eq!(picking(&[once(face)], &[CONTRAST, alone.clone()]), Ok(()));
    }
    // Beside other end items on its line, as RGB levels' Auto beside its pickers.
    let spot = Picker {
        id: "spot",
        ..LEVEL
    };
    let beside = line(&[End::Picker("spot"), End::Picker("level")]);
    assert_eq!(
        picking(&[spot, once(Face::Text)], &[CONTRAST, beside]),
        Ok(())
    );
    let refused = Err(DefinitionError::Once("level"));
    let quad = Row::Slider(Slider::new("contrast").end(End::Picker("level")));
    assert_eq!(picking(&[once(Face::Text)], &[quad]), refused);
    let either = Face::Either(ButtonIcon::Landscape, ButtonIcon::Portrait);
    assert_eq!(picking(&[once(either)], &[CONTRAST, alone]), refused);
}

/// A spread line (`LineStart::Spread`) draws labelled pickers alone: an action beside them
/// or a one-shot picker among them is refused (decision 107).
#[test]
fn a_spread_line_holds_pickers_that_are_not_one_shot() {
    const CONTRAST: Row = Row::Slider(Slider::new("contrast"));
    let spread = |end: Vec<End>| Row::Line {
        start: LineStart::Spread,
        readouts: &[],
        end: Box::leak(end.into()),
    };
    let once = Picker {
        id: "fit",
        once: Some(Face::Text),
        icon: None,
        ..LEVEL
    };
    let spot = Picker {
        id: "spot",
        ..LEVEL
    };
    let plain = spread(vec![End::Picker("level"), End::Picker("spot")]);
    assert_eq!(picking(&[LEVEL, spot], &[CONTRAST, plain]), Ok(()));
    let refused = Err(DefinitionError::SpreadLine);
    let acting = spread(vec![
        End::Picker("level"),
        action("rotate", Face::Icon(ButtonIcon::RotateLeft), false),
    ]);
    assert_eq!(picking(&[LEVEL], &[CONTRAST, acting]), refused);
    let one_shot = spread(vec![End::Picker("level"), End::Picker("fit")]);
    assert_eq!(picking(&[LEVEL, once], &[CONTRAST, one_shot]), refused);
}

/// A readout of a photo mode's reading shows a reading Adjust photo mode of its tool's,
/// with a dash for no reading; and two readouts share a line (decision 139).
#[test]
fn a_readout_of_a_reading_shows_a_reading_photo_mode_s() {
    const ZONE: ReadoutDef = ReadoutDef {
        id: "zone",
        texts: &["ev", ReadoutDef::NONE],
        decimals: 1,
        swatch: false,
        mode: Some("read"),
    };
    let read = AdjustDef {
        id: "read",
        operation: "toneequal",
        view: None,
        gestures: &[Gesture::Click],
        secondary: &[],
        guides: None,
        level_grid: false,
        reads: Some("mask_at"),
        scroll: false,
    };
    let tilt = AdjustDef {
        id: "tilt",
        gestures: &[],
        reads: None,
        ..read
    };
    let lined = |readouts: &[ReadoutDef]| {
        let line = Row::Line {
            start: LineStart::None,
            readouts: Box::leak(readouts.into()),
            end: &[End::Picker("level")],
        };
        ProcessingDefinition {
            pickers: &[LEVEL],
            adjust: Box::leak(Box::new([read, tilt])),
            ..page(with_mode(&[
                Row::slider("contrast"),
                Row::Setting(CHART),
                line,
            ]))
        }
        .check()
    };
    let change = ReadoutDef {
        id: "change",
        ..ZONE
    };
    assert_eq!(lined(&[ZONE, change]), Ok(()));
    assert_eq!(lined(&[ZONE, ZONE]), Err(DefinitionError::Readout("zone")));
    for (case, readout) in [
        (
            "a mode that reads nothing",
            ReadoutDef {
                mode: Some("tilt"),
                ..ZONE
            },
        ),
        (
            "no such mode",
            ReadoutDef {
                mode: Some("gone"),
                ..ZONE
            },
        ),
        (
            "no dash",
            ReadoutDef {
                texts: &["ev"],
                ..ZONE
            },
        ),
    ] {
        assert_eq!(
            lined(&[readout]),
            Err(DefinitionError::Readout("zone")),
            "{case}"
        );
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
        mode: None,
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
        ..Group::NONE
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
    // A line holds at least one end item, but for a warning line, which is its words alone.
    assert_eq!(
        picking(&[], &[line(control, None, &[])]),
        Err(DefinitionError::EmptyLine)
    );
    let warning = |ids| Row::Line {
        start: LineStart::Warning(ids),
        readouts: &[],
        end: &[],
    };
    let contrast = Row::Slider(Slider::new("contrast"));
    assert_eq!(
        picking(&[], &[contrast.clone(), warning(&["too_dark"])]),
        Ok(())
    );
    assert_eq!(
        picking(&[], &[contrast.clone(), warning(&[])]),
        Err(DefinitionError::EmptyLine)
    );
    assert_eq!(
        picking(
            &[],
            &[contrast, warning(&["too_dark"]), warning(&["too_dark"])]
        ),
        Err(DefinitionError::DuplicateWarning("too_dark"))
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

/// A default shortcut is a key on one of the tool's actions, never a menu's button
/// (decision 98); the app's registry reads the key and refuses one another action takes.
#[test]
fn a_default_shortcut_is_a_key_on_one_of_the_tool_s_actions() {
    let keyed = |shortcuts: &[ShortcutDef]| {
        let rows = with_mode(&[
            Row::Slider(Slider::new("contrast")),
            line(LineStart::Label("turn"), None, &[button("rotate")]),
            line(
                LineStart::Label("look"),
                None,
                &[End::Action(ActionEnd {
                    id: "looks",
                    face: Face::Icon(ButtonIcon::PrimariesMenu),
                    menu: &["soft", "plain"],
                    reads: &[],
                    unported: false,
                })],
            ),
        ]);
        let definition = page(rows);
        let tool = ToolDefinition {
            shortcuts: Box::leak(shortcuts.into()),
            ..definition.tool
        };
        ProcessingDefinition { tool, ..definition }.check()
    };
    let on = |action, key| ShortcutDef { action, key };
    assert_eq!(keyed(&[]), Ok(()));
    assert_eq!(keyed(&[on("rotate", "R")]), Ok(()));
    assert_eq!(keyed(&[on("rotate", "R"), on("rotate", "Ctrl+R")]), Ok(()));
    assert_eq!(keyed(&[on("soft", "S")]), Ok(()));
    let unknown = |id| Err(DefinitionError::UnknownShortcutAction(id));
    // An action the tool lacks, a control, and a menu's button, which runs nothing.
    assert_eq!(keyed(&[on("spin", "S")]), unknown("spin"));
    assert_eq!(keyed(&[on("contrast", "C")]), unknown("contrast"));
    assert_eq!(keyed(&[on("looks", "L")]), unknown("looks"));
    assert_eq!(
        keyed(&[on("rotate", " ")]),
        Err(DefinitionError::ShortcutKey("rotate"))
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

/// A tool follows other tools' actions, never one of its own, whose writes are the
/// action's (decision 27).
#[test]
fn a_tool_follows_no_action_of_its_own() {
    let following = |follows_actions: &'static [ActionRef]| {
        ProcessingDefinition {
            follows_actions,
            ..DEFINITION
        }
        .check()
    };
    const OTHER: ActionRef = ActionRef {
        tool: "orientation",
        action: "rotate_90_clockwise",
    };
    const OWN: ActionRef = ActionRef {
        tool: "look",
        action: "rotate_90_clockwise",
    };
    assert_eq!(DEFINITION.tool.id, OWN.tool);
    assert_eq!(following(&[OTHER]), Ok(()));
    assert_eq!(
        following(&[OTHER, OWN]),
        Err(DefinitionError::FollowsItself("rotate_90_clockwise"))
    );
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

/// A processing tool's line of fields holds values it works out, each once among its
/// lines, whose ids are their own; fields of settings are a utility's alone, and fields of
/// controls are tested apart.
#[test]
fn a_processing_tool_s_fields_are_values_it_works_out() {
    const CONTRAST_ROW: Row = Row::Slider(Slider::new("contrast"));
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
    let worked = |id, before| Field {
        of: FieldOf::Worked { id, refusals: &[] },
        before,
        unit: None,
    };
    let line = |id, fields: &[Field]| {
        Row::Fields(Fields {
            id,
            words: "sample-size",
            labelled: false,
            controls: &[],
            fields: Box::leak(fields.into()),
        })
    };
    let refused = |id| Err(DefinitionError::Fields(id));
    // `rows` after Contrast's row, on [`PAGE`]'s first tab.
    let checked = |rows: &[Row]| {
        let mut all = vec![CONTRAST_ROW];
        all.extend(rows.iter().cloned());
        page(with_mode(&all)).check()
    };
    let size = || {
        line(
            "size",
            &[
                worked("width", None),
                worked("height", Some(Separator::Times)),
            ],
        )
    };
    assert_eq!(size().setting_rows().count(), 0);
    assert!(size().controls().is_empty());
    assert_eq!(checked(&[size()]), Ok(()));
    let tool = page(with_mode(&[CONTRAST_ROW, size()]));
    assert_eq!(tool.worked().collect::<Vec<_>>(), ["width", "height"]);
    // A setting's field.
    let setting = Field {
        of: FieldOf::Setting(WIDTH),
        ..worked("width", None)
    };
    let settings = line("size", &[setting, worked("height", Some(Separator::Times))]);
    assert_eq!(settings.setting_rows().count(), 1);
    assert_eq!(checked(&[settings]), refused("size"));
    // A value twice, in one line or in two.
    let twice = line(
        "size",
        &[
            worked("width", None),
            worked("width", Some(Separator::Times)),
        ],
    );
    assert_eq!(checked(&[twice]), refused("size"));
    let other = line(
        "other",
        &[
            worked("width", None),
            worked("depth", Some(Separator::Times)),
        ],
    );
    assert_eq!(checked(&[size(), other]), refused("other"));
    // Two lines of one id.
    let again = line(
        "size",
        &[
            worked("depth", None),
            worked("area", Some(Separator::Times)),
        ],
    );
    assert_eq!(checked(&[size(), again]), refused("size"));
    // A value whose id is no snake_case.
    let named = line(
        "size",
        &[
            worked("Width", None),
            worked("height", Some(Separator::Times)),
        ],
    );
    assert_eq!(checked(&[named]), Err(DefinitionError::Id("Width")));
}

/// A processing tool's line of fields may hold number controls of its own, each in no
/// other field and no other row, `Fields::controls` naming them in order, a control that can
/// be above 0, and one that can hold 0 where it is unknown.
#[test]
fn a_processing_tool_s_fields_may_be_number_controls_of_its_own() {
    let field = |control, unknown, before| Field {
        of: FieldOf::Control {
            control,
            decimals: 1,
            unknown,
            list: None,
        },
        before,
        unit: None,
    };
    let line = |id, controls: &'static [&'static str], fields: &[Field]| {
        Row::Fields(Fields {
            id,
            words: "sample-amounts",
            labelled: false,
            controls,
            fields: Box::leak(fields.into()),
        })
    };
    let refused = |id| Err(DefinitionError::Fields(id));
    // `rows` after the mode's, on [`PAGE`]'s first tab, with `extra` controls.
    let checked = |rows: &[Row], extra: &[Control]| {
        let mut all = vec![MODE];
        all.extend(rows.iter().cloned());
        let mut controls: Vec<Control> = PAGE_CONTROLS.iter().map(|c| Control { ..*c }).collect();
        controls.extend(extra.iter().map(|c| Control { ..*c }));
        ProcessingDefinition {
            controls: Box::leak(controls.into_boxed_slice()),
            ..page(Box::leak(all.into_boxed_slice()))
        }
        .check()
    };
    let amounts = || {
        line(
            "amounts",
            &["detail", "contrast"],
            &[
                field("detail", false, None),
                field("contrast", false, Some(Separator::At)),
            ],
        )
    };
    assert_eq!(amounts().controls(), ["detail", "contrast"]);
    assert_eq!(amounts().setting_rows().count(), 0);
    assert_eq!(checked(&[amounts()], &[]), Ok(()));
    // A separator before the second is optional for a control, and none before the first.
    let bare = line(
        "amounts",
        &["detail", "contrast"],
        &[field("detail", false, None), field("contrast", false, None)],
    );
    assert_eq!(checked(&[bare], &[]), Ok(()));
    let leading = line(
        "amounts",
        &["detail", "contrast"],
        &[
            field("detail", false, Some(Separator::At)),
            field("contrast", false, None),
        ],
    );
    assert_eq!(checked(&[leading], &[]), refused("amounts"));
    // The row's controls are its fields', in order.
    for controls in [&["contrast", "detail"][..], &["detail"], &[]] {
        let listed = line(
            "amounts",
            Box::leak(controls.to_vec().into_boxed_slice()),
            &[field("detail", false, None), field("contrast", false, None)],
        );
        assert_eq!(checked(&[listed], &[]), refused("amounts"), "{controls:?}");
    }
    // A control the tool lacks, a choice, and a control in two fields.
    for other in ["colour", "mode", "detail"] {
        let held = line(
            "amounts",
            Box::leak(Box::new(["detail", other])),
            &[field("detail", false, None), field(other, false, None)],
        );
        assert_eq!(checked(&[held], &[]), refused("amounts"), "{other}");
    }
    // A control in a field of two lines, or in a field and a row of its own.
    let again = line(
        "again",
        &["detail", "radius"],
        &[field("detail", false, None), field("radius", false, None)],
    );
    assert_eq!(checked(&[amounts(), again], &[]), refused("again"));
    let own = Row::Slider(Slider::new("detail"));
    assert_eq!(
        checked(&[own, amounts()], &[]),
        Err(DefinitionError::Rows {
            control: "detail",
            rows: 2
        })
    );
    // A field may hold 0 as an unknown value only where its control's range starts there,
    // and shows only a control that can be above 0.
    let shift = Control::number("shift", (-1.0, 1.0), 0.1, 0.0, None);
    let (below, never) = (
        Control::number("below", (-1.0, 0.0), 0.1, 0.0, None),
        Control::number("never", (0.0, 0.0), 0.1, 0.0, None),
    );
    for (extra, unknown, ok) in [
        (shift, true, false),
        (shift, false, true),
        (below, false, false),
        (never, false, false),
    ] {
        let id = extra.id;
        let held = line(
            "amounts",
            Box::leak(Box::new(["detail", id])),
            &[field("detail", false, None), field(id, unknown, None)],
        );
        // Contrast has the row of its own, which the line leaves it.
        let checked = checked(&[Row::Slider(Slider::new("contrast")), held], &[extra]);
        assert_eq!(checked.is_ok(), ok, "{id} unknown {unknown}: {checked:?}");
    }
}

/// A field's list is cut to what operations compute, named by snake_case ids, at least one:
/// the definition refuses one that reads nothing or reads an id that is none. Two lists may
/// read the same value of an operation, as Lens correction's focal length and distance do,
/// and no value of two operations, or of a computed value's row, which would be reported
/// twice.
#[test]
fn a_field_s_list_names_what_it_is_cut_to() {
    static EMPTY: FieldList = FieldList { reads: &[] };
    static BAD: FieldList = FieldList {
        reads: &[ComputedRead {
            id: "Min Focal",
            operation: "lens",
        }],
    };
    static FOCAL: FieldList = FieldList {
        reads: &[ComputedRead {
            id: "min_focal",
            operation: "lens",
        }],
    };
    static OTHER: FieldList = FieldList {
        reads: &[ComputedRead {
            id: "min_focal",
            operation: "grain",
        }],
    };
    let amounts = |lists: [Option<&'static FieldList>; 2]| {
        let field = |control, list: Option<&'static FieldList>| Field {
            of: FieldOf::Control {
                control,
                decimals: 1,
                unknown: false,
                list: list.copied(),
            },
            before: None,
            unit: None,
        };
        Row::Fields(Fields {
            id: "amounts",
            words: "sample-amounts",
            labelled: false,
            controls: &["detail", "contrast"],
            fields: Box::leak(Box::new([
                field("detail", lists[0]),
                field("contrast", lists[1]),
            ])),
        })
    };
    let reported = |computed: Option<Row>, lists: [Option<&'static FieldList>; 2]| {
        let mut rows = vec![MODE, amounts(lists)];
        rows.extend(computed);
        page(Box::leak(rows.into_boxed_slice()))
    };
    let own = Row::Computed(Computed {
        id: "min_focal",
        operation: "lens",
        unit: None,
        decimals: 0,
    });
    let refused = |id| Err(DefinitionError::Fields(id));
    assert_eq!(reported(None, [Some(&FOCAL), None]).check(), Ok(()));
    assert_eq!(reported(None, [None, None]).check(), Ok(()));
    assert_eq!(
        reported(None, [Some(&EMPTY), None]).check(),
        refused("amounts")
    );
    assert_eq!(
        reported(None, [None, Some(&BAD)]).check(),
        Err(DefinitionError::Id("Min Focal"))
    );
    // The same value read by two lists is one; of two operations, or of a row of its own,
    // in either order, is two.
    assert_eq!(reported(None, [Some(&FOCAL), Some(&FOCAL)]).check(), Ok(()));
    let twice = Err(DefinitionError::DuplicateComputed("min_focal"));
    assert_eq!(reported(None, [Some(&FOCAL), Some(&OTHER)]).check(), twice);
    assert_eq!(
        reported(Some(own.clone()), [Some(&FOCAL), None]).check(),
        twice
    );
    let first = page(Box::leak(Box::new([
        MODE,
        own,
        amounts([Some(&FOCAL), None]),
    ])));
    assert_eq!(first.check(), twice);
}

/// A tool reports each value its lists are cut to once, by id, with its computed rows', in
/// the page's order, a list's after the rows before its line.
#[test]
fn the_lists_values_are_reported_once_in_the_page_s_order() {
    static LISTS: [FieldList; 2] = [
        FieldList {
            reads: &[
                ComputedRead {
                    id: "min_focal",
                    operation: "lens",
                },
                ComputedRead {
                    id: "max_focal",
                    operation: "lens",
                },
            ],
        },
        FieldList {
            reads: &[ComputedRead {
                id: "min_focal",
                operation: "lens",
            }],
        },
    ];
    let field = |control, list: &'static FieldList| Field {
        of: FieldOf::Control {
            control,
            decimals: 1,
            unknown: false,
            list: Some(*list),
        },
        before: None,
        unit: None,
    };
    let line = Row::Fields(Fields {
        id: "amounts",
        words: "sample-amounts",
        labelled: false,
        controls: &["detail", "contrast"],
        fields: Box::leak(Box::new([
            field("detail", &LISTS[0]),
            field("contrast", &LISTS[1]),
        ])),
    });
    let applied = Row::Computed(Computed {
        id: "applied",
        operation: "grain",
        unit: None,
        decimals: 2,
    });
    let definition = page(Box::leak(Box::new([applied, MODE, line])));
    let reported: Vec<_> = (definition.computed(&definition.defaults()).into_iter())
        .map(|(computed, shown)| (computed.id, computed.operation, shown))
        .collect();
    assert_eq!(
        reported,
        [
            ("applied", "grain", true),
            ("min_focal", "lens", true),
            ("max_focal", "lens", true),
        ]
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

/// A preset row's option that turns a picker on, as White Balance's Light's
/// Pick an area… turns `spot` on, is that picker's one place while the row is drawn: an
/// option of the row, named once, and a picker of the tool.
#[test]
fn a_preset_row_s_option_is_a_picker_s_one_place() {
    const LOOK: Row = Row::Preset {
        preset: "look",
        style: ChoiceStyle::List,
        end: &[],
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
                follows: false,
                typed: &[],
                custom: false,
                listed: false,
                layout: PresetLayout::PLAIN,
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
    // The row's own end item for the picker is its one place, the option a second door:
    // White Balance's Light, with ◎ at its end and Pick an area… in its list.
    const LOOK_ENDED: Row = Row::Preset {
        preset: "look",
        style: ChoiceStyle::List,
        end: &[End::Picker("level")],
    };
    assert_eq!(with(&[("spot", "level")], &[LOOK_ENDED, CONTRAST]), Ok(()));
    assert_eq!(with(&[], &[LOOK_ENDED, CONTRAST]), Ok(()));
    assert_eq!(with(&[("spot", "level")], &[LOOK_ENDED, QUAD]), rows(2));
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

/// A tool's pickers and Adjust photo modes share one namespace of snake_case ids, which
/// clients name them by (decision 124).
#[test]
fn photo_modes_ids_are_unique_across_pickers_and_adjust_photo_modes() {
    let quad = [Row::Slider(
        Slider::new("contrast").end(End::Picker("level")),
    )];
    let adjusting = |adjust: &[AdjustDef]| {
        let mut all = vec![Row::Setting(CHART)];
        all.extend(quad.iter().cloned());
        ProcessingDefinition {
            pickers: &[LEVEL],
            adjust: Box::leak(adjust.into()),
            ..page(with_mode(&all))
        }
        .check()
    };
    let tilt = AdjustDef {
        id: "tilt",
        operation: "exposure",
        view: None,
        gestures: &[],
        secondary: &[],
        guides: None,
        level_grid: false,
        reads: None,
        scroll: false,
    };
    assert_eq!(adjusting(&[tilt]), Ok(()));
    let named = |id| AdjustDef { id, ..tilt };
    assert_eq!(
        adjusting(&[named("level")]),
        Err(DefinitionError::DuplicatePhotoMode("level"))
    );
    assert_eq!(
        adjusting(&[tilt, tilt]),
        Err(DefinitionError::DuplicatePhotoMode("tilt"))
    );
    assert_eq!(
        adjusting(&[named("Tilt")]),
        Err(DefinitionError::Id("Tilt"))
    );
}

/// An Adjust photo mode that reads takes its click as its place, a click alone, and leaves
/// the drag and the secondary press alone (decision 139).
#[test]
fn a_reading_adjust_photo_mode_takes_a_click_alone() {
    let reading = |gestures: &'static [Gesture], secondary: &'static [Gesture]| {
        let read = AdjustDef {
            id: "read",
            operation: "toneequal",
            view: None,
            gestures,
            secondary,
            guides: None,
            level_grid: false,
            reads: Some("mask_at"),
            scroll: true,
        };
        ProcessingDefinition {
            adjust: Box::leak(Box::new([read])),
            ..PAGE
        }
        .check()
    };
    use Gesture::{Area, Click, Shape};
    assert_eq!(reading(&[Click], &[]), Ok(()));
    let refused = Err(DefinitionError::ReadingGestures("read"));
    for (case, gestures, secondary) in [
        ("secondary gestures", &[Click][..], &[Shape][..]),
        ("a secondary click", &[Click], &[Click]),
        ("no press", &[], &[]),
        ("an area too", &[Click, Area], &[]),
        ("a drag alone", &[Area], &[]),
        ("a shape too", &[Click, Shape], &[]),
        ("a click twice", &[Click, Click], &[]),
    ] {
        assert_eq!(reading(gestures, secondary), refused, "{case}");
    }
}

/// A scroll acts on the reading at its place, so only an Adjust photo mode that reads
/// takes it (decision 139).
#[test]
fn an_adjust_photo_mode_that_takes_the_scroll_reads() {
    let checked = |reads, scroll, gestures: &'static [Gesture]| {
        let mode = AdjustDef {
            id: "read",
            operation: "toneequal",
            view: None,
            gestures,
            secondary: &[],
            guides: None,
            level_grid: false,
            reads,
            scroll,
        };
        ProcessingDefinition {
            adjust: Box::leak(Box::new([mode])),
            ..PAGE
        }
        .check()
    };
    let places = &[Gesture::Click][..];
    for (case, reads, scroll, gestures, expected) in [
        ("reads and scrolls", Some("mask_at"), true, places, Ok(())),
        ("reads alone", Some("mask_at"), false, places, Ok(())),
        ("neither", None, false, &[][..], Ok(())),
        (
            "scrolls with no reading",
            None,
            true,
            &[][..],
            Err(DefinitionError::ScrollReads("read")),
        ),
    ] {
        assert_eq!(checked(reads, scroll, gestures), expected, "{case}");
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
        Err(DefinitionError::DuplicatePhotoMode("level"))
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
        ..Group::NONE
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
        ..Group::NONE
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
/// alone, and its settings the tool's, which a picker may then read.
#[test]
fn a_reference_row_names_a_picker_that_writes_nothing_and_its_settings() {
    const MEASURE: Picker = Picker {
        id: "measure",
        writes: &[],
        settings: &["reference_l"],
        ..LEVEL
    };
    let reference = |picker, values, photo| Row::Reference {
        picker,
        values,
        photo,
    };
    let row = reference("measure", &["reference_l"], "reference_photo");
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
    let clash = reference("measure", &["chart"], "reference_photo");
    assert_eq!(
        picking(&[MEASURE], &[contrast.clone(), clash]),
        Err(DefinitionError::DuplicateSetting("chart"))
    );
    let named = reference("measure", &["reference_l"], "Photo");
    assert_eq!(
        picking(&[MEASURE], &[contrast.clone(), named]),
        Err(DefinitionError::Id("Photo"))
    );
    // It keeps an L, or an L, h and c, never other numbers of them.
    let lch = reference(
        "measure",
        &["reference_l", "reference_h", "reference_c"],
        "reference_photo",
    );
    assert_eq!(picking(&[MEASURE], &[contrast.clone(), lch]), Ok(()));
    for values in [
        &[][..],
        &["reference_l", "reference_h"],
        &["a", "b", "c", "d"],
    ] {
        let row = reference("measure", values, "reference_photo");
        assert_eq!(
            picking(&[MEASURE], &[contrast.clone(), row]),
            Err(DefinitionError::ReferenceValues("measure")),
            "{values:?}"
        );
    }
}

/// A pick warnings row (decision 88) names a picker of the tool that writes controls, once;
/// it shows no control and no picker of its own.
#[test]
fn a_pick_warnings_row_names_a_picker_that_writes_once() {
    let quad = Row::Slider(Slider::new("contrast").end(End::Picker("level")));
    let last = Row::PickWarnings { picker: "level" };
    assert!(last.controls().is_empty() && last.pickers().next().is_none());
    assert_eq!(picking(&[LEVEL], &[quad.clone(), last.clone()]), Ok(()));
    let wrong = Err(DefinitionError::PickWarnings("level"));
    assert_eq!(
        picking(&[LEVEL], &[quad.clone(), last.clone(), last.clone()]),
        wrong
    );
    let shows = Picker {
        writes: &[],
        ..LEVEL
    };
    assert_eq!(picking(&[shows], &[quad.clone(), last.clone()]), wrong);
    let other = Row::PickWarnings { picker: "spot" };
    assert_eq!(
        picking(&[LEVEL], &[quad, other]),
        Err(DefinitionError::PickWarnings("spot"))
    );
}

#[test]
fn rows_that_follow_a_setting_hold_no_preset_row() {
    // A preset row writes controls, so it never follows the app's settings either:
    // a control it alone shows would vanish with the setting's other option.
    let look = Row::Preset {
        preset: "look",
        style: ChoiceStyle::List,
        end: &[],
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
            follows: false,
            typed: &[],
            custom: false,
            listed: false,
            layout: PresetLayout::PLAIN,
        }],
        ..PAGE
    };
    assert_eq!(
        definition.check(),
        Err(DefinitionError::SettingCondition("chart"))
    );
}

/// A preset row's layout names options of the row, and places the photo's listed options
/// only where the row lists them: White Balance's Light lists the camera's presets before
/// Custom, with a separator before Calibration reference.
#[test]
fn a_preset_row_s_layout_names_its_own_options() {
    const LOOK: Row = Row::Preset {
        preset: "look",
        style: ChoiceStyle::List,
        end: &[],
    };
    const AMOUNT: Row = Row::Slider(Slider::new("amount"));
    let with = |listed: bool, layout: PresetLayout| {
        let preset = PresetRow {
            id: "look",
            options: &["soft", "crisp"],
            controls: &["amount"],
            pickers: &[],
            follows: false,
            typed: &[],
            custom: false,
            listed,
            layout,
        };
        ProcessingDefinition {
            tool: ToolDefinition {
                before: &[LOOK, AMOUNT],
                ..PAGE.tool
            },
            preset_rows: Box::leak(Box::new([preset])),
            ..PAGE
        }
        .check()
    };
    let laid = PresetLayout {
        listed_before: Some("crisp"),
        separator_before: Some("crisp"),
        only_matching: Some("crisp"),
        tips: true,
    };
    assert_eq!(with(true, laid), Ok(()));
    // The options are the row's own; the listed ones' place needs the row to list.
    let refused = Err(DefinitionError::PresetLayout("look"));
    assert_eq!(with(false, laid), refused);
    for layout in [
        PresetLayout {
            listed_before: Some("sharp"),
            ..laid
        },
        PresetLayout {
            separator_before: Some("sharp"),
            ..laid
        },
        PresetLayout {
            only_matching: Some("sharp"),
            ..laid
        },
    ] {
        assert_eq!(with(true, layout), refused);
    }
    // A separator alone holds where the row lists none.
    let apart = PresetLayout {
        listed_before: None,
        ..laid
    };
    assert_eq!(with(false, apart), Ok(()));
}

#[test]
fn a_preset_row_writes_controls_the_tool_has_and_is_in_one_row_at_most() {
    const AMOUNT: Row = Row::Slider(Slider::new("amount"));
    const LOOK: Row = Row::Preset {
        preset: "look",
        style: ChoiceStyle::List,
        end: &[],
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
            follows: false,
            typed: &[],
            custom: false,
            listed: false,
            layout: PresetLayout::PLAIN,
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
        follows: false,
        typed: &[],
        custom: false,
        listed: false,
        layout: PresetLayout::PLAIN,
    }];
    assert_eq!(with(presets, &[AMOUNT]), Ok(()));
    // A control in no row of its own shows through a preset row that writes it, once
    // the row is placed, as White Balance's `light` shows through Settings.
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
        end: &[],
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
        follows: false,
        typed: &[],
        custom: false,
        listed: false,
        layout: PresetLayout::PLAIN,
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

/// A preset row has options of its own or lists the photo's (decision 27), and the
/// controls it writes need no row of their own, as Denoise's `profile_a` and `profile_b`
/// show only through its list.
#[test]
fn a_preset_row_needs_options_of_its_own_or_listed() {
    const LOOK: Row = Row::Preset {
        preset: "look",
        style: ChoiceStyle::List,
        end: &[],
    };
    let check = |listed: bool| {
        let preset = PresetRow {
            id: "look",
            options: &[],
            controls: &["amount"],
            pickers: &[],
            follows: false,
            typed: &[],
            custom: false,
            listed,
            layout: PresetLayout::PLAIN,
        };
        ProcessingDefinition {
            tool: ToolDefinition {
                before: &[LOOK],
                ..PAGE.tool
            },
            preset_rows: Box::leak(Box::new([preset])),
            ..PAGE
        }
        .check()
    };
    assert_eq!(check(false), Err(DefinitionError::PresetOptions("look")));
    // `amount` has no row of its own: the listing row writes it.
    assert_eq!(check(true), Ok(()));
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
                follows: false,
                typed: &[],
                custom: false,
                listed: false,
                layout: PresetLayout::PLAIN,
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
    // As White Balance shows its light, x and y, as temperature and tint and as hue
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
            main_controls: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            header: &[],
            toolbar: &[],
            cursors: &[],
            well: &[],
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
fn a_tab_offers_show_as_only_with_one_band_graph_over_sliders_of_its_own() {
    // As the tone equalizer's page: its bands' sliders and the graph over them.
    static BANDS: &[Row] = &[
        Row::Slider(Slider::new("exposure")),
        Row::Custom {
            widget: Widget::Equalizer,
            controls: &["exposure"],
        },
    ];
    static CHOICE: &[Row] = &[Row::Choice {
        control: "mode",
        style: ChoiceStyle::List,
        end: &[],
    }];
    // The graph with its slider on the other tab.
    static GRAPH_ONLY: &[Row] = &[Row::Custom {
        widget: Widget::Equalizer,
        controls: &["exposure"],
    }];
    static SLIDER_AND_CHOICE: &[Row] = &[
        Row::Slider(Slider::new("exposure")),
        Row::Choice {
            control: "mode",
            style: ChoiceStyle::List,
            end: &[],
        },
    ];
    static MENU: &[MenuItem] = &[MenuItem {
        place: Place::Options,
        section: Section::EDIT,
        order: 200,
        entry: MenuEntry::Action(SHOW_AS_SLIDERS),
    }];
    let with = |tabs: &'static [Tab], show_as: &'static [ShowAsTab], menus: &'static [MenuItem]| {
        ProcessingDefinition {
            tool: ToolDefinition {
                id: "look",
                tabs,
                before: &[],
                after: &[],
                main_controls: &[],
                reset: Reset::Tool,
                presets: true,
                open_at_first: false,
                menus,
                header: &[],
                toolbar: &[],
                cursors: &[],
                well: &[],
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
            show_as,
            readouts: &[],
            controls: &CONTROLS[..2],
            preset_rows: &[],
            views: &[],
            pickers: &[],
            facts: None,
        }
    };
    static TWO: &[Tab] = &[
        Tab {
            id: Some("bands"),
            rows: BANDS,
        },
        Tab {
            id: Some("other"),
            rows: CHOICE,
        },
    ];
    static GRAPH_ON_ANOTHER_TAB: &[Tab] = &[
        Tab {
            id: Some("graph"),
            rows: GRAPH_ONLY,
        },
        Tab {
            id: Some("sliders"),
            rows: SLIDER_AND_CHOICE,
        },
    ];
    static ONE: &[Tab] = &[Tab {
        id: Some("bands"),
        rows: &[
            Row::Slider(Slider::new("exposure")),
            Row::Custom {
                widget: Widget::Equalizer,
                controls: &["exposure"],
            },
            Row::Choice {
                control: "mode",
                style: ChoiceStyle::List,
                end: &[],
            },
        ],
    }];
    static OFFERED: &[ShowAsTab] = &[sliders("bands")];
    static OTHER: &[ShowAsTab] = &[sliders("other")];
    static MISSING: &[ShowAsTab] = &[sliders("missing")];
    static TWICE: &[ShowAsTab] = &[sliders("bands"), sliders("bands")];
    static GRAPH: &[ShowAsTab] = &[sliders("graph")];
    assert_eq!(with(TWO, OFFERED, MENU).check(), Ok(()));
    // The tab with no graph, a tab that is not there, one named twice, a graph whose slider
    // is on another tab, and a tool with no tab strip.
    for (tabs, show_as, tab) in [
        (TWO, OTHER, "other"),
        (TWO, MISSING, "missing"),
        (TWO, TWICE, "bands"),
        (GRAPH_ON_ANOTHER_TAB, GRAPH, "graph"),
        (ONE, OFFERED, "bands"),
    ] {
        assert_eq!(
            with(tabs, show_as, &[]).check(),
            Err(DefinitionError::ShowAs(tab)),
            "{show_as:?}"
        );
    }
    // A tool's one untitled tab offers it too, named by `ShowAsTab::UNTITLED`, its strip's
    // row the switch's alone; named by an id it has none of, or beside another tab, it does
    // not.
    static UNTITLED: &[Tab] = &[Tab {
        id: None,
        rows: ONE[0].rows,
    }];
    static UNNAMED: &[ShowAsTab] = &[sliders(ShowAsTab::UNTITLED)];
    assert_eq!(with(UNTITLED, UNNAMED, MENU).check(), Ok(()));
    assert_eq!(
        with(UNTITLED, OFFERED, &[]).check(),
        Err(DefinitionError::ShowAs("bands"))
    );
    assert_eq!(
        with(TWO, UNNAMED, &[]).check(),
        Err(DefinitionError::ShowAs(ShowAsTab::UNTITLED))
    );
    // Its menu names the action only where a tab offers it.
    assert_eq!(
        with(TWO, &[], MENU).check(),
        Err(DefinitionError::UnknownMenuAction(SHOW_AS_SLIDERS))
    );
}

/// Rows that follow a view (`Row::WhenView`) are on a tab that offers Show as, some, and an
/// end item that rows of each view declare, as a photo mode's button, is declared once in
/// each view, never twice in one nor again outside the views.
#[test]
fn rows_follow_a_view_of_a_tab_that_offers_show_as() {
    const TILT: AdjustDef = AdjustDef {
        id: "tilt",
        operation: "exposure",
        view: None,
        gestures: &[],
        secondary: &[],
        guides: None,
        level_grid: false,
        reads: None,
        scroll: false,
    };
    const MODE_LINE: Row = Row::Line {
        start: LineStart::None,
        readouts: &[],
        end: &[End::Mode(ModeEnd {
            id: "tilt",
            icon: ButtonIcon::Straighten,
            unported: false,
        })],
    };
    static BANDS: [Row; 4] = [
        MODE,
        Row::Slider(Slider::new("detail")),
        Row::Slider(Slider::new("contrast")),
        Row::Custom {
            widget: Widget::Equalizer,
            controls: &["detail", "contrast"],
        },
    ];
    // The tab "main" with its bands, then `rows`.
    let following = |rows: &[Row], show_as: &'static [ShowAsTab]| {
        let mut main = BANDS.to_vec();
        main.extend(rows.iter().cloned());
        let page = page(Box::leak(main.into_boxed_slice()));
        ProcessingDefinition {
            adjust: &[TILT],
            show_as,
            ..page
        }
        .check()
    };
    static OFFERED: &[ShowAsTab] = &[sliders("main")];
    let when = |view, rows: &'static [Row]| Row::WhenView { view, rows };
    let each = [
        when(OpensIn::Sliders, &[MODE_LINE]),
        when(OpensIn::Second, &[MODE_LINE]),
    ];
    assert_eq!(following(&each, OFFERED), Ok(()));
    // One view's rows alone, and the other view's rows beside the same mode declared
    // outside.
    assert_eq!(following(&each[1..], OFFERED), Ok(()));
    // A tab that does not offer Show as, or the wrong one, refuses them.
    assert_eq!(
        following(&each, &[]),
        Err(DefinitionError::ViewCondition("sliders"))
    );
    // A tool's one untitled tab, which draws no strip, takes them as a titled one does,
    // where it offers Show as.
    let lone = |show_as: &'static [ShowAsTab]| {
        let mut only = BANDS.to_vec();
        only.extend(each.iter().cloned());
        only.push(FINE_TUNING);
        let rows = Box::leak(only.into_boxed_slice());
        let tabs = Box::leak(Box::new([Tab { id: None, rows }]));
        ProcessingDefinition {
            tool: ToolDefinition { tabs, ..PAGE.tool },
            adjust: &[TILT],
            show_as,
            ..PAGE
        }
        .check()
    };
    static UNNAMED: &[ShowAsTab] = &[sliders(ShowAsTab::UNTITLED)];
    assert_eq!(lone(UNNAMED), Ok(()));
    assert_eq!(lone(&[]), Err(DefinitionError::ViewCondition("sliders")));
    let elsewhere = ProcessingDefinition {
        tool: ToolDefinition {
            tabs: Box::leak(Box::new([
                Tab {
                    id: Some("main"),
                    rows: Box::leak(BANDS.to_vec().into_boxed_slice()),
                },
                Tab {
                    id: Some("fine"),
                    rows: Box::leak(Box::new([FINE_TUNING, each[1].clone()])),
                },
            ])),
            ..PAGE.tool
        },
        show_as: OFFERED,
        ..PAGE
    };
    assert_eq!(
        elsewhere.check(),
        Err(DefinitionError::ViewCondition("second"))
    );
    // So do the rows outside the tabs, which hold no tab of the strip.
    let bands = page(Box::leak(BANDS.to_vec().into_boxed_slice()));
    let outside = ProcessingDefinition {
        tool: ToolDefinition {
            after: Box::leak(Box::new([each[1].clone()])),
            ..bands.tool
        },
        show_as: OFFERED,
        ..bands
    };
    assert_eq!(
        outside.check(),
        Err(DefinitionError::ViewCondition("second"))
    );
    // With rows, as every condition's.
    assert_eq!(
        following(&[when(OpensIn::Second, &[])], OFFERED),
        Err(DefinitionError::Empty("second"))
    );
    // The same end twice in one view, or once in a view and once outside any, is the
    // action's id twice.
    let twice = [each[1].clone(), when(OpensIn::Second, &[MODE_LINE])];
    assert_eq!(
        following(&twice, OFFERED),
        Err(DefinitionError::DuplicateAction("tilt"))
    );
    let beside = [MODE_LINE, each[1].clone()];
    assert_eq!(
        following(&beside, OFFERED),
        Err(DefinitionError::DuplicateAction("tilt"))
    );
}

/// A tab offering Show as, opening in its sliders.
const fn sliders(tab: &'static str) -> ShowAsTab {
    ShowAsTab {
        tab,
        opens_in: OpensIn::Sliders,
    }
}

/// Four colour wheels' controls, each wheel's Luminance, Hue and Chroma, as Colour
/// balance's, and a toggle.
static WHEEL_CONTROLS: [Control; 13] = [
    Control::number(
        "a_luminance",
        (-100.0, 100.0),
        1.0,
        0.0,
        Some(Unit::Percent),
    ),
    Control::number("a_hue", (0.0, 360.0), 1.0, 0.0, Some(Unit::Degrees)),
    Control::number("a_chroma", (0.0, 100.0), 1.0, 0.0, Some(Unit::Percent)),
    Control::number(
        "b_luminance",
        (-100.0, 100.0),
        1.0,
        0.0,
        Some(Unit::Percent),
    ),
    Control::number("b_hue", (0.0, 360.0), 1.0, 0.0, Some(Unit::Degrees)),
    Control::number("b_chroma", (0.0, 100.0), 1.0, 0.0, Some(Unit::Percent)),
    Control::number(
        "c_luminance",
        (-100.0, 100.0),
        1.0,
        0.0,
        Some(Unit::Percent),
    ),
    Control::number("c_hue", (0.0, 360.0), 1.0, 0.0, Some(Unit::Degrees)),
    Control::number("c_chroma", (0.0, 100.0), 1.0, 0.0, Some(Unit::Percent)),
    Control::number(
        "d_luminance",
        (-100.0, 100.0),
        1.0,
        0.0,
        Some(Unit::Percent),
    ),
    Control::number("d_hue", (0.0, 360.0), 1.0, 0.0, Some(Unit::Degrees)),
    Control::number("d_chroma", (0.0, 100.0), 1.0, 0.0, Some(Unit::Percent)),
    Control::flag("show", false),
];

/// The wheels' controls in order, each wheel's Luminance, Hue and Chroma.
const WHEELS: [&str; 12] = [
    "a_luminance",
    "a_hue",
    "a_chroma",
    "b_luminance",
    "b_hue",
    "b_chroma",
    "c_luminance",
    "c_hue",
    "c_chroma",
    "d_luminance",
    "d_hue",
    "d_chroma",
];

/// A wheel's plain group of its three sliders, as Colour grading's.
const fn wheel(id: &'static str, controls: &'static [Row]) -> Row {
    Row::Group(Group {
        id,
        kind: GroupKind::Plain,
        rows: controls,
        ..Group::NONE
    })
}

/// A tool of two tabs, the first `rows`, offering Show as on it, opening in its second
/// view, as Colour Balance's Colour grading.
fn wheels_tool(rows: &'static [Row]) -> ProcessingDefinition {
    let tabs: &'static [Tab] = Box::leak(Box::new([
        Tab {
            id: Some("grading"),
            rows,
        },
        Tab {
            id: Some("other"),
            rows: &[Row::Toggle {
                control: "show",
                end: &[],
            }],
        },
    ]));
    ProcessingDefinition {
        tool: ToolDefinition {
            tabs,
            before: &[],
            after: &[],
            ..PAGE.tool
        },
        show_as: &[ShowAsTab {
            tab: "grading",
            opens_in: OpensIn::Second,
        }],
        controls: &WHEEL_CONTROLS,
        ..PAGE
    }
}

#[test]
fn colour_wheels_are_four_wheels_each_a_plain_group_of_its_own() {
    static A: &[Row] = &[
        Row::slider("a_luminance"),
        Row::slider("a_hue"),
        Row::slider("a_chroma"),
    ];
    static B: &[Row] = &[
        Row::slider("b_luminance"),
        Row::slider("b_hue"),
        Row::slider("b_chroma"),
    ];
    static C: &[Row] = &[
        Row::slider("c_luminance"),
        Row::slider("c_hue"),
        Row::slider("c_chroma"),
    ];
    static D: &[Row] = &[
        Row::slider("d_luminance"),
        Row::slider("d_hue"),
        Row::slider("d_chroma"),
    ];
    static GRADING: &[Row] = &[
        Row::Custom {
            widget: Widget::ColourWheels,
            controls: &WHEELS,
        },
        wheel("a", A),
        wheel("b", B),
        wheel("c", C),
        wheel("d", D),
    ];
    assert_eq!(wheels_tool(GRADING).check(), Ok(()));
    assert_eq!(
        Group::wheel(GRADING, &WHEELS[3..6]).map(|g| g.id),
        Some("b")
    );
    // Its controls not as Colour Balance's: in the wrong order, the hue last; three wheels;
    // a toggle among them.
    static OUT_OF_ORDER: [&str; 12] = [
        "a_luminance",
        "a_chroma",
        "a_hue",
        "b_luminance",
        "b_hue",
        "b_chroma",
        "c_luminance",
        "c_hue",
        "c_chroma",
        "d_luminance",
        "d_hue",
        "d_chroma",
    ];
    static THREE: [&str; 9] = [
        "a_luminance",
        "a_hue",
        "a_chroma",
        "b_luminance",
        "b_hue",
        "b_chroma",
        "c_luminance",
        "c_hue",
        "c_chroma",
    ];
    for controls in [&OUT_OF_ORDER[..], &THREE[..]] {
        let rows: &'static [Row] = Box::leak(Box::new([
            Row::Custom {
                widget: Widget::ColourWheels,
                controls,
            },
            wheel("a", A),
            wheel("b", B),
            wheel("c", C),
            wheel("d", D),
        ]));
        assert_eq!(
            wheels_tool(rows).check(),
            Err(DefinitionError::Widget(Widget::ColourWheels)),
            "{controls:?}"
        );
    }
    static TOGGLED: [&str; 12] = [
        "a_luminance",
        "a_hue",
        "show",
        "b_luminance",
        "b_hue",
        "b_chroma",
        "c_luminance",
        "c_hue",
        "c_chroma",
        "d_luminance",
        "d_hue",
        "d_chroma",
    ];
    let toggled: &'static [Row] = Box::leak(Box::new([
        Row::Custom {
            widget: Widget::ColourWheels,
            controls: &TOGGLED,
        },
        wheel("a", A),
        wheel("b", B),
        wheel("c", C),
        wheel("d", D),
    ]));
    let offering_none = ProcessingDefinition {
        show_as: &[],
        ..wheels_tool(toggled)
    };
    assert_eq!(
        offering_none.check(),
        Err(DefinitionError::Widget(Widget::ColourWheels))
    );
    // A wheel's sliders outside any plain group, which the wheels' view could not show.
    static LOOSE: &[Row] = &[
        Row::Custom {
            widget: Widget::ColourWheels,
            controls: &WHEELS,
        },
        Row::slider("a_luminance"),
        Row::slider("a_hue"),
        Row::slider("a_chroma"),
        wheel("b", B),
        wheel("c", C),
        wheel("d", D),
    ];
    assert_eq!(
        wheels_tool(LOOSE).check(),
        Err(DefinitionError::ShowAs("grading"))
    );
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
            main_controls: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus: &[],
            header: &[],
            toolbar: &[],
            cursors: &[],
            well: &[],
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

/// A mode sits at a slider's end or a line's, a compute at a line's (decision 107), each
/// with an id of its own, the compute's among the actions, and each unported until what it
/// runs is built; the compute is one of the tool's actions, and both have their words.
#[test]
fn a_mode_and_a_compute_are_drawn_disabled_until_they_are_built() {
    const fn mode(id: &'static str, unported: bool) -> End {
        End::Mode(ModeEnd {
            id,
            icon: ButtonIcon::Straighten,
            unported,
        })
    }
    const fn compute(id: &'static str, unported: bool) -> End {
        End::Compute(ComputeEnd {
            id,
            face: Face::Text,
            unported,
            computed: &[],
        })
    }
    let contrast = || Row::Slider(Slider::new("contrast"));
    let moded = Row::Slider(Slider::new("contrast").end(mode("freehand_rotation", true)));
    let structure = line(
        LineStart::Label("structure"),
        None,
        &[mode("vertical", true), compute("auto", true)],
    );
    assert_eq!(picking(&[], &[moded.clone(), structure.clone()]), Ok(()));
    let definition = ProcessingDefinition {
        pickers: &[],
        ..page(with_mode(&[Row::Setting(CHART), moded, structure]))
    };
    assert_eq!(definition.own_actions(), [("auto", true)]);
    assert_eq!(definition.action_ids(), [("auto", true)]);
    let words = crate::messages::of(&definition);
    for id in [
        "tool-page-cursor-freehand_rotation",
        "tool-page-cursor-freehand_rotation-how",
        "tool-page-cursor-vertical",
        "tool-page-action-auto-label",
        "tool-page-action-auto-full",
        "tool-page-action-auto-promise",
    ] {
        assert!(words.iter().any(|w| w == id), "{id}: {words:?}");
    }
    // Built before what it runs is.
    for end in [mode("vertical", false), compute("auto", false)] {
        let ported = line(LineStart::Label("structure"), None, &[end]);
        assert_eq!(
            picking(&[], &[contrast(), ported]),
            Err(DefinitionError::EndNotBuilt(end.id()))
        );
    }
    // Built over a readout its tool declares, which it works from (decision 19).
    let ported = line(
        LineStart::Label("structure"),
        None,
        &[compute("auto", false)],
    );
    let reading = ProcessingDefinition {
        readouts: &[OperationReadout {
            id: "mask_histogram",
            operation: "toneequal",
        }],
        ..page(with_mode(&[Row::Setting(CHART), contrast(), ported]))
    };
    assert_eq!(reading.check(), Ok(()));
    // A compute at a slider's end is drawn as its quad, with an icon: a text button is not.
    let wand = End::Compute(ComputeEnd {
        id: "auto",
        face: Face::Icon(ButtonIcon::Wand),
        unported: false,
        computed: &[],
    });
    let wanded = Row::Slider(Slider::new("contrast").end(wand));
    let wands = ProcessingDefinition {
        readouts: &[OperationReadout {
            id: "mask_histogram",
            operation: "toneequal",
        }],
        ..page(with_mode(&[Row::Setting(CHART), wanded.clone()]))
    };
    assert_eq!(wands.check(), Ok(()));
    // Its id is an action's: the tool's once, a line's included.
    let twice = ProcessingDefinition {
        readouts: wands.readouts,
        ..page(with_mode(&[
            Row::Setting(CHART),
            wanded,
            line(
                LineStart::Label("structure"),
                None,
                &[compute("auto", false)],
            ),
        ]))
    };
    assert_eq!(twice.check(), Err(DefinitionError::DuplicateAction("auto")));
    let computed = Row::Slider(Slider::new("contrast").end(compute("auto", true)));
    assert_eq!(
        picking(&[], &[computed]),
        Err(DefinitionError::EndNotDrawn("contrast"))
    );
    // Ids of their own.
    let twice = line(
        LineStart::Label("structure"),
        None,
        &[mode("vertical", true), mode("vertical", true)],
    );
    assert_eq!(
        picking(&[], &[contrast(), twice]),
        Err(DefinitionError::DuplicateAction("vertical"))
    );
    let shared = line(
        LineStart::Label("structure"),
        None,
        &[compute("auto", true), action("auto", Face::Text, true)],
    );
    assert_eq!(
        picking(&[], &[contrast(), shared]),
        Err(DefinitionError::DuplicateAction("auto"))
    );
    let named = line(
        LineStart::Label("structure"),
        None,
        &[mode("Vertical", true)],
    );
    assert_eq!(
        picking(&[], &[contrast(), named]),
        Err(DefinitionError::Id("Vertical"))
    );
}

/// A view sits at a line's or a slider's end with an id of its own among the tool's views
/// (decision 107), found by `view_shown`, with its words.
#[test]
fn a_view_is_a_line_s_end_with_an_id_of_its_own() {
    const fn view(id: &'static str) -> End {
        End::View(ViewEnd {
            id,
            operation: "toneequal",
        })
    }
    let contrast = || Row::Slider(Slider::new("contrast"));
    let shown = line(LineStart::Label("zones"), None, &[view("zones")]);
    assert_eq!(picking(&[], &[contrast(), shown.clone()]), Ok(()));
    let definition = page(with_mode(&[Row::Setting(CHART), contrast(), shown]));
    assert_eq!(
        definition.view_shown("zones").map(|v| v.operation),
        Some("toneequal")
    );
    assert_eq!(definition.views_shown().count(), 1);
    // No action of the tool's.
    assert!(definition.own_actions().is_empty());
    let words = crate::messages::of(&definition);
    for id in [
        "tool-page-view-zones-label",
        "tool-page-view-zones-full",
        "tool-page-view-zones-promise",
        "tool-page-view-zones-shown",
    ] {
        assert!(words.iter().any(|w| w == id), "{id}: {words:?}");
    }
    // A slider's too, as Colour Balance's eyes, but no choice's.
    let slid = Row::Slider(Slider::new("contrast").end(view("zones")));
    assert_eq!(picking(&[], &[slid]), Ok(()));
    const VIEWED: &[End] = &[view("zones")];
    let chosen = Row::Choice {
        control: "mode",
        style: ChoiceStyle::List,
        end: VIEWED,
    };
    assert_eq!(
        picking(&[], &[contrast(), chosen]),
        Err(DefinitionError::EndNotDrawn("zones"))
    );
    // Its id snake_case, and the tool's views' once.
    let named = line(LineStart::Label("zones"), None, &[view("Zones")]);
    assert_eq!(
        picking(&[], &[contrast(), named]),
        Err(DefinitionError::Id("Zones"))
    );
    let twice = line(
        LineStart::Label("zones"),
        None,
        &[view("zones"), view("zones")],
    );
    assert_eq!(
        picking(&[], &[contrast(), twice]),
        Err(DefinitionError::DuplicateViewEnd("zones"))
    );
}

/// A group's header draws a compute and a view alone, on a collapsible or options group: any
/// other end, and any end on a plain group, whose title is no button, is refused. A compute
/// takes an id of its own among the tool's actions.
#[test]
fn a_group_s_header_holds_a_compute_or_a_view_on_a_collapsible_or_options_group_alone() {
    let wand = End::Compute(ComputeEnd {
        id: "fit",
        face: Face::Icon(ButtonIcon::Straighten),
        unported: true,
        computed: &[],
    });
    let eye = End::View(ViewEnd {
        id: "zones",
        operation: "toneequal",
    });
    let mode = End::Mode(ModeEnd {
        id: "freehand_rotation",
        icon: ButtonIcon::Straighten,
        unported: true,
    });
    for kind in [GroupKind::Collapsible, GroupKind::Options] {
        let ends = |ends: &[End]| page_ending(&[group_ending("fit", kind, CONTRAST, ends)]);
        assert_eq!(ends(&[wand, eye]).check(), Ok(()), "{kind:?}");
        for end in [
            End::Picker("level"),
            action("rotate", Face::Text, true),
            End::Warning("flat"),
            mode,
            End::Show("white_balance"),
        ] {
            assert_eq!(
                ends(&[wand, end]).check(),
                Err(DefinitionError::GroupEnd("fit")),
                "{kind:?}: {end:?}"
            );
        }
    }
    for end in [wand, eye] {
        let plain = page_ending(&[group_ending("fit", GroupKind::Plain, CONTRAST, &[end])]);
        assert_eq!(
            plain.check(),
            Err(DefinitionError::GroupEnd("fit")),
            "{end:?}"
        );
    }
    // The id is an action's, once among the tool's actions, and snake_case.
    let twice = group_ending("fit", GroupKind::Options, CONTRAST, &[wand, wand]);
    assert_eq!(
        page_ending(&[twice]).check(),
        Err(DefinitionError::DuplicateAction("fit"))
    );
    let shared = group_ending("fit", GroupKind::Options, CONTRAST, &[wand]);
    let line = line(
        LineStart::Label("structure"),
        None,
        &[action("fit", Face::Text, true)],
    );
    assert_eq!(
        page_ending(&[line, shared]).check(),
        Err(DefinitionError::DuplicateAction("fit"))
    );
    // A built compute works from a readout its tool declares, as a line's does.
    let built = End::Compute(ComputeEnd {
        unported: false,
        ..ComputeEnd {
            id: "fit",
            face: Face::Text,
            unported: true,
            computed: &[],
        }
    });
    let built = group_ending("fit", GroupKind::Options, CONTRAST, &[built]);
    assert_eq!(
        page_ending(std::slice::from_ref(&built)).check(),
        Err(DefinitionError::EndNotBuilt("fit"))
    );
    // Or from what an operation computes (decision 87), with no readout.
    let computing = End::Compute(ComputeEnd {
        id: "fit",
        face: Face::Text,
        unported: false,
        computed: &[ComputedRead {
            id: "lensfun_autoscale",
            operation: "lens",
        }],
    });
    let computing = group_ending("fit", GroupKind::Options, CONTRAST, &[computing]);
    assert_eq!(page_ending(&[computing]).check(), Ok(()));
}

/// A one-shot picker (`Picker::once`) is the one picker a group's header draws, on a
/// collapsible or options group, an icon or a text: a picker that stays on needs an area and
/// a mode, which a header has none of, and a plain group's title is no button.
#[test]
fn a_group_s_header_holds_a_one_shot_picker_but_none_that_stays_on() {
    let once = |face| Picker {
        once: Some(face),
        icon: None,
        ..LEVEL
    };
    let header = |picker: Picker, kind| {
        let group = group_ending("fit", kind, CONTRAST, &[End::Picker("level")]);
        ProcessingDefinition {
            pickers: Box::leak(Box::new([picker])),
            ..page_ending(&[Row::Setting(CHART), group])
        }
        .check()
    };
    for kind in [GroupKind::Collapsible, GroupKind::Options] {
        for face in [Face::Text, Face::Icon(ButtonIcon::Wand)] {
            assert_eq!(header(once(face), kind), Ok(()), "{kind:?}: {face:?}");
        }
        assert_eq!(
            header(LEVEL, kind),
            Err(DefinitionError::GroupEnd("fit")),
            "{kind:?}: a picker that stays on"
        );
    }
    assert_eq!(
        header(once(Face::Text), GroupKind::Plain),
        Err(DefinitionError::GroupEnd("fit"))
    );
    // An icon of each of two states is an action's face alone, as on a line.
    let either = Face::Either(ButtonIcon::Landscape, ButtonIcon::Portrait);
    assert_eq!(
        header(once(either), GroupKind::Options),
        Err(DefinitionError::Once("level"))
    );
}

/// A mode that is built turns on one of the tool's Adjust photo modes (decision 124), as
/// Freehand rotation's does, its cursor sharing its id; one naming none is refused, and so is a
/// cursor of its id that turns another photo mode on.
#[test]
fn a_built_mode_turns_on_one_of_the_tool_s_adjust_photo_modes() {
    use crate::definition::{CursorDef, CursorDoes, CursorGroup, Surface, ToolCursor};
    const TILT: AdjustDef = AdjustDef {
        id: "tilt",
        operation: "exposure",
        view: None,
        gestures: &[],
        secondary: &[],
        guides: None,
        level_grid: false,
        reads: None,
        scroll: false,
    };
    let cursor = |id: &'static str, mode: &'static str| ToolCursor {
        cursor: CursorDef {
            id,
            group: CursorGroup::Geometry,
            icon: "straighten",
            key: None,
            order: 100,
            gestures: &[],
            surfaces: &[Surface::Viewer],
            options: &[],
        },
        does: CursorDoes::Mode(mode),
        unported: false,
    };
    let built = |id: &'static str, adjust: &'static [AdjustDef], cursors: Vec<ToolCursor>| {
        let rows = [
            Row::Setting(CHART),
            Row::Slider(Slider::new("contrast").end(End::Mode(ModeEnd {
                id,
                icon: ButtonIcon::Straighten,
                unported: false,
            }))),
        ];
        let page = page(with_mode(&rows));
        ProcessingDefinition {
            tool: ToolDefinition {
                cursors: Box::leak(cursors.into()),
                ..page.tool
            },
            pickers: &[],
            adjust,
            ..page
        }
        .check()
    };
    assert_eq!(built("tilt", &[TILT], vec![]), Ok(()));
    assert_eq!(built("tilt", &[TILT], vec![cursor("tilt", "tilt")]), Ok(()));
    assert_eq!(
        built("tilt", &[], vec![]),
        Err(DefinitionError::EndNotBuilt("tilt"))
    );
    const LEAN: AdjustDef = AdjustDef { id: "lean", ..TILT };
    assert_eq!(
        built("tilt", &[TILT, LEAN], vec![cursor("tilt", "lean")]),
        Err(DefinitionError::DuplicateAction("tilt"))
    );
}

/// A control in no row is accepted where the follow writes list it (decision 126); a
/// followed control the tool lacks, one listed twice, or a fallback that is no option of a
/// choice is refused.
#[test]
fn a_control_in_no_row_is_one_the_follow_writes_list() {
    let tabs: &'static [Tab] = Box::leak(Box::new([Tab {
        id: None,
        rows: Box::leak(Box::new([ROWS[1].clone()])),
    }]));
    let rowless = |followed: &'static [Followed]| ProcessingDefinition {
        tool: ToolDefinition {
            tabs,
            ..DEFINITION.tool
        },
        adjust: &[],
        followed,
        ..DEFINITION
    };
    assert_eq!(
        rowless(&[]).check(),
        Err(DefinitionError::Rows {
            control: "exposure",
            rows: 0
        })
    );
    const EXPOSURE: Followed = Followed {
        control: "exposure",
        rewrite: Rewrite::Never,
    };
    rowless(&[EXPOSURE]).check().unwrap();
    const MODE_SOFT: Followed = Followed {
        control: "mode",
        rewrite: Rewrite::Fallback("soft"),
    };
    rowless(&[EXPOSURE, MODE_SOFT]).check().unwrap();
    for wrong in [
        Followed {
            control: "lens",
            rewrite: Rewrite::Never,
        },
        Followed {
            control: "mode",
            rewrite: Rewrite::Fallback("medium"),
        },
        Followed {
            control: "preserve",
            rewrite: Rewrite::Fallback("soft"),
        },
        EXPOSURE,
    ] {
        let followed: &'static [Followed] = Box::leak(Box::new([EXPOSURE, wrong]));
        assert_eq!(
            rowless(followed).check(),
            Err(DefinitionError::Followed(wrong.control))
        );
    }
    let with_mode = ProcessingDefinition {
        adjust: &[],
        followed: &[Followed {
            control: "mode",
            rewrite: Rewrite::Fallback("hard"),
        }],
        ..DEFINITION
    };
    assert_eq!(with_mode.fallback("mode"), Some(ControlValue::Choice(1)));
    assert_eq!(DEFINITION.fallback("mode"), None);
}

/// A control kept with no row (decision 126) is the tool's, listed once, and has no row.
#[test]
fn a_control_kept_with_no_row_is_the_tool_s_once_and_rowless() {
    let tabs: &'static [Tab] = Box::leak(Box::new([Tab {
        id: None,
        rows: Box::leak(Box::new([ROWS[1].clone()])),
    }]));
    let rowless = |kept: &'static [&'static str]| ProcessingDefinition {
        tool: ToolDefinition {
            tabs,
            ..DEFINITION.tool
        },
        adjust: &[],
        kept,
        ..DEFINITION
    };
    rowless(&["exposure"]).check().unwrap();
    for (kept, wrong) in [
        (&["lens"][..], "lens"),
        (&["exposure", "exposure"], "exposure"),
        // `mode` has its row.
        (&["exposure", "mode"], "mode"),
    ] {
        let kept: &'static [&'static str] = Box::leak(kept.to_vec().into_boxed_slice());
        assert_eq!(rowless(kept).check(), Err(DefinitionError::Kept(wrong)));
    }
}

/// A mapping row names a control of the tool with a transfer of its kind, a choice's
/// pairing every option once with a stored value of its own (decision 51).
#[test]
fn a_mapping_row_fits_its_control() {
    use crate::mapping::{Map, Mapping};
    use crate::testing::MAPPED;
    MAPPED.check().unwrap();
    let with = |control: &'static str, map: Map| ProcessingDefinition {
        mapping: Box::leak(Box::new([Mapping {
            control,
            param: crate::Owned::new("grain", "strength"),
            map,
        }])),
        ..MAPPED
    };
    let missing = &[("smooth", 0), ("balanced", 1)];
    let twice = &[("smooth", 0), ("balanced", 1), ("no_overshoot", 1)];
    for (control, map) in [
        ("lens", Map::Same),
        ("shape", Map::Same),
        ("middle_grey", Map::Choice(missing)),
        ("strength", Map::Choice(missing)),
        ("shape", Map::Choice(missing)),
        ("shape", Map::Choice(twice)),
    ] {
        assert_eq!(
            with(control, map).check(),
            Err(DefinitionError::Mapping(control))
        );
    }
}

/// An icon of each of two states is an action's face (`Face::Either`), each state worded
/// (`messages::action_states`), never a compute's; and a preset row's end items count as
/// any row's (`Row::end`).
#[test]
fn an_icon_of_each_state_is_an_action_s_face_worded_by_each_state() {
    let either = Face::Either(ButtonIcon::Landscape, ButtonIcon::Portrait);
    let flip = line(
        LineStart::Label("flip"),
        None,
        &[action("flip", either, false)],
    );
    let definition = ProcessingDefinition {
        pickers: &[],
        ..page(with_mode(&[
            Row::Setting(CHART),
            Row::Slider(Slider::new("contrast")),
            flip,
        ]))
    };
    assert_eq!(definition.check(), Ok(()));
    let words = crate::messages::of(&definition);
    for id in [
        "tool-page-action-flip-first",
        "tool-page-action-flip-second",
    ] {
        assert!(words.iter().any(|word| word == id), "{id} in {words:?}");
    }
    let compute = End::Compute(ComputeEnd {
        id: "auto",
        face: either,
        unported: true,
        computed: &[],
    });
    let computed = line(LineStart::Label("auto"), None, &[compute]);
    assert_eq!(
        picking(&[], &[Row::Slider(Slider::new("contrast")), computed]),
        Err(DefinitionError::EitherCompute("auto"))
    );
}

/// The zones' histogram draws its tool's readout (decision 19), which the tool declares.
#[test]
fn a_zones_histogram_needs_a_readout_of_its_tool() {
    let strip = Row::Custom {
        widget: Widget::ZonesHistogram,
        controls: &[],
    };
    let none = page(with_mode(&[
        Row::Setting(CHART),
        Row::Slider(Slider::new("contrast")),
        strip.clone(),
    ]));
    assert_eq!(
        none.check(),
        Err(DefinitionError::Widget(Widget::ZonesHistogram))
    );
    let declared = ProcessingDefinition {
        readouts: &[OperationReadout {
            id: "mask_histogram",
            operation: "toneequal",
        }],
        ..page(with_mode(&[
            Row::Setting(CHART),
            Row::Slider(Slider::new("contrast")),
            strip,
        ]))
    };
    assert_eq!(declared.check(), Ok(()));
}

/// AgX's and Sigmoid's strips draw what their tool gives from all its values, so they
/// name no control.
#[test]
fn an_agx_or_sigmoid_strip_names_no_control() {
    for widget in [Widget::AgxCurve, Widget::SigmoidCurve] {
        let strip = |controls: &'static [&'static str]| {
            page(with_mode(Box::leak(Box::new([
                Row::Custom { widget, controls },
                Row::Slider(Slider::new("contrast")),
            ]))))
            .check()
        };
        assert_eq!(strip(&[]), Ok(()));
        assert_eq!(strip(&["contrast"]), Err(DefinitionError::Widget(widget)));
    }
}

/// The tonal ranges' graph reads three percentages of its tool's, each with a row of its
/// own: it edits none, so it is no row of theirs.
#[test]
fn a_tonal_ranges_graph_reads_three_percentages_each_with_a_row_of_its_own() {
    let graph = |controls: &'static [&'static str], rows: &[Row]| {
        let mut all = vec![
            Row::Slider(Slider::new("contrast")),
            Row::Custom {
                widget: Widget::TonalRanges,
                controls,
            },
        ];
        all.extend(rows.iter().cloned());
        let mut every: Vec<Control> = PAGE_CONTROLS.iter().map(|c| Control { ..*c }).collect();
        for id in ["shadows", "centre", "highlights"] {
            every.push(Control::number(
                id,
                (0.0, 300.0),
                1.0,
                100.0,
                Some(Unit::Percent),
            ));
        }
        ProcessingDefinition {
            controls: Box::leak(every.into_boxed_slice()),
            ..page(with_mode(Box::leak(all.into_boxed_slice())))
        }
        .check()
    };
    let three = &["shadows", "centre", "highlights"];
    let sliders = [
        Row::Slider(Slider::new("shadows")),
        Row::Slider(Slider::new("centre")),
        Row::Slider(Slider::new("highlights")),
    ];
    assert_eq!(graph(three, &sliders), Ok(()));
    // Two controls, a number with no unit, and a control the tool lacks.
    for controls in [
        &["shadows", "centre"][..],
        &["shadows", "centre", "contrast"],
        &["shadows", "centre", "colour"],
    ] {
        assert_eq!(
            graph(controls, &sliders),
            Err(DefinitionError::Widget(Widget::TonalRanges)),
            "{controls:?}"
        );
    }
    // A control the graph names and no row of its own shows.
    assert_eq!(
        graph(three, &sliders[..2]),
        Err(DefinitionError::Rows {
            control: "highlights",
            rows: 0,
        })
    );
}

/// The levels graph is the one row of three numbers of its tool's, their handles: none of
/// them has a row of its own too.
#[test]
fn a_levels_graph_is_the_one_row_of_three_numbers() {
    let graph = |controls: &'static [&'static str], rows: &[Row]| {
        let mut all = vec![
            Row::Slider(Slider::new("contrast")),
            Row::Custom {
                widget: Widget::Levels,
                controls,
            },
        ];
        all.extend(rows.iter().cloned());
        let mut every: Vec<Control> = PAGE_CONTROLS.iter().map(|c| Control { ..*c }).collect();
        for id in ["black", "grey", "white"] {
            every.push(Control::number(id, (0.0, 1.0), 0.02, 0.5, None));
        }
        ProcessingDefinition {
            controls: Box::leak(every.into_boxed_slice()),
            ..page(with_mode(Box::leak(all.into_boxed_slice())))
        }
        .check()
    };
    assert_eq!(graph(&["black", "grey", "white"], &[]), Ok(()));
    // Two controls, a control the tool lacks, and one that is no number.
    for controls in [
        &["black", "grey"][..],
        &["black", "grey", "missing"],
        &["black", "grey", "colour"],
    ] {
        assert_eq!(
            graph(controls, &[]),
            Err(DefinitionError::Widget(Widget::Levels)),
            "{controls:?}"
        );
    }
    // A handle with a slider of its own is a second row.
    assert_eq!(
        graph(
            &["black", "grey", "white"],
            &[Row::Slider(Slider::new("grey"))]
        ),
        Err(DefinitionError::Rows {
            control: "grey",
            rows: 2,
        })
    );
}

/// Rows after the tabs that show on one tab only (`Row::WhenTab`): the tab is one of the
/// strip's, and the rows are some.
#[test]
fn rows_follow_a_tab_of_the_strip() {
    const ROWS: &[Row] = &[Row::Slider(Slider::new("detail"))];
    let follow = |tab, rows: &'static [Row]| {
        let after: &'static [Row] = Box::leak(Box::new([Row::WhenTab { tab, rows }]));
        let tabs: &'static [Tab] = Box::leak(Box::new([
            Tab {
                id: Some("hue"),
                rows: &[],
            },
            Tab {
                id: Some("saturation"),
                rows: &[],
            },
        ]));
        let tool = ToolDefinition {
            tabs,
            before: &[],
            after,
            ..PAGE.tool
        };
        ProcessingDefinition { tool, ..PAGE }.check()
    };
    // The page's other controls have no rows here, which is all it lacks.
    assert_eq!(
        follow("saturation", ROWS),
        Err(DefinitionError::Rows {
            control: "amount",
            rows: 0
        })
    );
    assert_eq!(
        follow("missing", ROWS),
        Err(DefinitionError::TabCondition("missing"))
    );
    assert_eq!(follow("hue", &[]), Err(DefinitionError::Empty("hue")));
}

#[test]
fn options_groups_come_last_in_their_tab() {
    let details = group("details", GroupKind::Options, CONTRAST);
    let ranges = group("ranges", GroupKind::Options, &[action_line!("auto")]);
    // One, or several together, after the tab's other rows; a tab is its own page, so
    // the second tab's closed group after the first's options is no fault.
    assert_eq!(page_ending(std::slice::from_ref(&details)).check(), Ok(()));
    let both = [details.clone(), ranges.clone()];
    assert_eq!(page_ending(&both).check(), Ok(()));
    // A row or a feature group after one is the first fault, named.
    let main = Row::Slider(Slider::new("contrast"));
    let before = [
        group("details", GroupKind::Options, &[action_line!("auto")]),
        main,
    ];
    assert_eq!(
        page_ending(&before).check(),
        Err(DefinitionError::OptionsNotLast("contrast"))
    );
    let feature = group("feature", GroupKind::Collapsible, CONTRAST);
    let after = [details.clone(), feature, ranges.clone()];
    assert_eq!(
        page_ending(&after).check(),
        Err(DefinitionError::OptionsNotLast("feature"))
    );
    // A setting is named by its own id.
    let setting = [details.clone(), Row::Setting(CHART)];
    assert_eq!(
        page_ending(&setting).check(),
        Err(DefinitionError::OptionsNotLast(CHART.id))
    );
    // A plain group is a row too.
    let plain = group("plain", GroupKind::Plain, CONTRAST);
    let after = [ranges, plain, details];
    assert_eq!(
        page_ending(&after).check(),
        Err(DefinitionError::OptionsNotLast("plain"))
    );
}

#[test]
fn the_rows_of_a_mode_count_in_place_among_the_last_ones() {
    let details = group("details", GroupKind::Options, &[action_line!("auto")]);
    let mode = Row::When {
        control: "mode",
        is: &["bilateral"],
        rows: CONTRAST,
    };
    assert_eq!(
        page_ending(&[details, mode]).check(),
        Err(DefinitionError::OptionsNotLast("contrast"))
    );
}

#[test]
fn the_rows_before_and_after_the_tabs_are_part_of_each_tab_s_page() {
    // `page`'s `after` row, the mask toggle, follows an options group ending a tab, on
    // that tab alone.
    let details = group("details", GroupKind::Options, CONTRAST);
    assert_eq!(
        page(with_mode(std::slice::from_ref(&details))).check(),
        Err(DefinitionError::OptionsNotLast("mask"))
    );
    // Options groups of the `after` rows themselves, as the Colour Equalizer's, pass on
    // every tab, a collapsible group on the other tab before them included.
    let mut ending = page(with_mode(&[]));
    ending.tool.after = Box::leak(Box::new([
        Row::Toggle {
            control: "mask",
            end: &[],
        },
        group("details", GroupKind::Options, CONTRAST),
    ]));
    assert_eq!(ending.check(), Ok(()));
    // Rows before the tabs come first, so an options group there is followed by the tab's.
    let mut first = page(with_mode(&[]));
    first.tool.before = Box::leak(Box::new([
        group("details", GroupKind::Options, &[action_line!("auto")]),
        Row::Slider(Slider::new("amount")),
    ]));
    assert_eq!(
        first.check(),
        Err(DefinitionError::OptionsNotLast("amount"))
    );
}

/// A lens list row names a text control the mapping binds as it is, since its names are the
/// operation's for that parameter, and two ids of the operation's notes, one for each state.
#[test]
fn a_lens_list_row_shows_a_text_control_bound_as_it_is_with_two_notes() {
    use crate::Owned;
    use crate::mapping::{Map, Mapping};

    static CONTROLS: [Control; 2] = [
        Control::text_of("camera", "", 8),
        Control::number("crop", (0.0, 10.0), 0.1, 1.0, None),
    ];
    static BOUND: [Mapping; 2] = [
        Mapping {
            control: "camera",
            param: Owned::new("lens", "camera"),
            map: Map::Same,
        },
        Mapping {
            control: "crop",
            param: Owned::new("lens", "crop"),
            map: Map::Same,
        },
    ];
    let page = |rows: &'static [Row], mapping: &'static [Mapping]| ProcessingDefinition {
        tool: ToolDefinition {
            before: &[],
            after: &[],
            tabs: Box::leak(Box::new([Tab { id: None, rows }])),
            ..PAGE.tool
        },
        controls: &CONTROLS,
        kept: &["crop"],
        mapping,
        ..PAGE
    };
    const fn list(control: &'static str, found: &'static str, none: &'static str) -> Row {
        Row::LensList {
            control,
            not_found: found,
            not_detected: none,
        }
    }
    static GOOD: [Row; 1] = [list("camera", "camera_not_found", "camera_not_detected")];
    static NUMBER: [Row; 1] = [list("crop", "a_note", "another_note")];
    static BAD_NOTE: [Row; 1] = [list("camera", "Not Found", "camera_not_detected")];
    static ONE_NOTE: [Row; 1] = [list("camera", "camera_not_found", "camera_not_found")];
    assert_eq!(page(&GOOD, &BOUND).check(), Ok(()));
    assert_eq!(
        page(&GOOD, &[]).check(),
        Err(DefinitionError::Row("camera"))
    );
    assert_eq!(
        page(&NUMBER, &BOUND).check(),
        Err(DefinitionError::Row("crop"))
    );
    assert_eq!(
        page(&BAD_NOTE, &BOUND).check(),
        Err(DefinitionError::Id("Not Found"))
    );
    assert_eq!(
        page(&ONE_NOTE, &BOUND).check(),
        Err(DefinitionError::Row("camera"))
    );
}
