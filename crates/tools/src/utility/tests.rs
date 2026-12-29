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
use crate::{
    ActionEnd, ButtonIcon, ChoiceStyle, ComputeEnd, Computed, Curve, End, Face, Group, SettingRow,
    Slider, Track, Widget, Word,
};

/// A row that edits nothing, Scopes' graph.
const GRAPH_ROW: Row = Row::Custom {
    widget: Widget::Scopes,
    controls: &[],
};

/// A utility whose page is `rows`, on one untitled tab.
fn with(rows: &'static [Row]) -> UtilityDefinition {
    UtilityDefinition {
        tool: ToolDefinition {
            id: "sample",
            tabs: Box::leak(Box::new([Tab { id: None, rows }])),
            before: &[],
            after: &[],
            main_controls: &[],
            reset: Reset::None,
            presets: false,
            open_at_first: false,
            menus: &[],
            header: &[],
            toolbar: &[],
            cursors: &[],
            well: &[],
            shortcuts: &[],
            lives: crate::Lives::ToolsPanel,
        },
        icon: "sample",
        measures: None,
        titles: &[],
        open: &[],
        rows_shown: false,
        tips: &[],
    }
}

const GRAPH: SettingRow = SettingRow {
    id: "graph",
    kind: ControlKind::Choice {
        options: &["bars", "lines"],
        default: 0,
        unported: &[],
    },
    decimals: 0,
    track: Track::Plain,
    key: None,
    words: None,
    end: &[],
};

const SLIDER: Slider = Slider {
    control: "brightness",
    decimals: 2,
    soft: None,
    hard: None,
    track: Track::Plain,
    fill: false,
    end: None,
    label: None,
    turned: false,
    default_noted: false,
    curve: Curve::Linear,
    step_reciprocal: None,
};

const COMPUTED: Computed = Computed {
    id: "level",
    operation: "exposure",
    unit: None,
    decimals: 2,
};

#[test]
fn every_utility_holds_together() {
    for utility in UTILITIES {
        assert_eq!(utility.check(), Ok(()), "{}", utility.tool.id);
    }
}

/// Every processing tool is closed at first; of the utilities, Collections, Scopes,
/// History and Info are open and Export closed (decision 93), until the person opens or
/// closes one.
#[test]
fn processing_tools_start_closed_and_the_utilities_as_declared() {
    for tool in crate::TOOLS {
        let tool = &tool.definition().tool;
        assert!(!tool.open_at_first, "{}", tool.id);
    }
    let open: Vec<(&str, bool)> = UTILITIES
        .iter()
        .map(|utility| (utility.tool.id, utility.tool.open_at_first))
        .collect();
    let expected = [
        ("scopes", true),
        ("history", true),
        ("collections", true),
        ("metadata", false),
        ("info", true),
        ("styles", false),
        ("export", false),
        ("import", true),
    ];
    assert_eq!(open, expected);
}

/// Settings, groups of both kinds, rows following a setting shown beside them, and
/// custom rows of a utility's widgets naming no control: what a utility holds.
#[test]
fn a_utility_holds_settings_groups_and_custom_rows() {
    let utility = with(&[
        Row::Setting(GRAPH),
        Row::WhenSetting {
            setting: "graph",
            is: &["lines"],
            rows: &[Row::Group(Group {
                id: "lines",
                kind: GroupKind::Plain,
                rows: &[GRAPH_ROW],
                ..Group::NONE
            })],
        },
        Row::Group(Group {
            id: "more",
            kind: GroupKind::Collapsible,
            rows: &[Row::Custom {
                widget: Widget::Scopes,
                controls: &[],
            }],
            ..Group::NONE
        }),
    ]);
    assert_eq!(utility.check(), Ok(()));
}

/// An action row waits for a utility's to be bound to the registry; a processing
/// tool's widget is drawn over its controls, which a utility has none of.
#[test]
fn a_utility_has_no_action_row_yet_and_no_processing_tool_s_widget() {
    let action = with(&[Row::Line {
        start: LineStart::None,
        readouts: &[],
        end: &[End::Action(ActionEnd {
            id: "refresh",
            face: Face::Text,
            menu: &[],
            reads: &[],
            unported: true,
        })],
    }]);
    assert_eq!(
        action.check(),
        Err(DefinitionError::UtilityAction("refresh"))
    );
    for widget in [
        Widget::Curve,
        Widget::ColourWheels,
        Widget::Equalizer,
        Widget::ZonesHistogram,
        Widget::TonalRanges,
        Widget::AgxCurve,
        Widget::SigmoidCurve,
        Widget::HueCurve,
        Widget::Levels,
        Widget::Swatches,
    ] {
        let rows = Box::leak(Box::new([Row::Custom {
            widget,
            controls: &[],
        }]));
        assert_eq!(with(rows).check(), Err(DefinitionError::Widget(widget)));
    }
}

/// A utility's ↺ is never a processing tool's; it may have a presets button.
#[test]
fn a_utility_s_header_has_no_tool_reset_and_may_have_presets() {
    let mut reset = with(&[]);
    reset.tool.reset = Reset::Tool;
    assert_eq!(reset.check(), Err(DefinitionError::UtilityHeader));
    let mut presets = with(&[]);
    presets.tool.presets = true;
    assert_eq!(presets.check(), Ok(()));
}

/// A utility declares no default shortcuts: its actions are the registry's own, which hold
/// their keys (decision 98).
#[test]
fn a_utility_has_no_default_shortcut() {
    let mut keyed = with(&[]);
    keyed.tool.shortcuts = &[crate::ShortcutDef {
        action: "undo",
        key: "U",
    }];
    assert_eq!(keyed.check(), Err(DefinitionError::UtilityShortcuts));
}

/// A utility's cursors wait for the Colour readout's design (`docs/cursors.md`).
#[test]
fn a_utility_has_no_cursor_yet() {
    let mut picking = with(&[]);
    picking.tool.cursors =
        crate::ProcessingTool::definition(&crate::processing::exposure::Exposure)
            .tool
            .cursors;
    assert_eq!(picking.check(), Err(DefinitionError::UtilityCursors));
}

/// Nor does a utility put items in a cursor group's list (decision 161).
#[test]
fn a_utility_has_no_well_item() {
    let mut listing = with(&[]);
    listing.tool.well = &[crate::WellItem {
        group: crate::CursorGroup::Geometry,
        order: 100,
        entry: crate::WellEntry::Action("undo"),
    }];
    assert_eq!(listing.check(), Err(DefinitionError::UtilityCursors));
}

/// Decision 92: a utility offers any number of registry actions for the Toolbar,
/// each once, none empty, each with an icon.
#[test]
fn a_utility_offers_any_number_of_toolbar_items_each_once() {
    const THREE: &[ToolbarItem] = &[
        item("undo", "undo"),
        item("redo", "redo"),
        item("reset", "reset"),
    ];
    const TWICE: &[ToolbarItem] = &[item("undo", "undo"), item("undo", "redo")];
    const EMPTY: &[ToolbarItem] = &[item("", "undo")];
    const NO_ICON: &[ToolbarItem] = &[ToolbarItem {
        action: "undo",
        icon: None,
    }];
    let mut offering = with(&[]);
    offering.tool.toolbar = THREE;
    assert_eq!(offering.check(), Ok(()));
    offering.tool.toolbar = TWICE;
    assert_eq!(
        offering.check(),
        Err(DefinitionError::DuplicateToolbarItem("undo"))
    );
    offering.tool.toolbar = EMPTY;
    assert_eq!(
        offering.check(),
        Err(DefinitionError::UnknownToolbarAction(""))
    );
    // A utility has no button to take an icon from.
    offering.tool.toolbar = NO_ICON;
    assert_eq!(offering.check(), Err(DefinitionError::ToolbarIcon("undo")));
}

/// Decision 93: a utility's header buttons each name an action once, with an icon, and
/// History declares Compress History.
#[test]
fn a_utility_s_header_buttons_each_name_an_action_once_with_an_icon() {
    const ONE: &[ToolbarItem] = &[item("compress-history", "compress-history")];
    const TWICE: &[ToolbarItem] = &[item("undo", "undo"), item("undo", "redo")];
    const NO_ICON: &[ToolbarItem] = &[ToolbarItem {
        action: "undo",
        icon: None,
    }];
    let mut holding = with(&[]);
    holding.tool.header = ONE;
    assert_eq!(holding.check(), Ok(()));
    holding.tool.header = TWICE;
    assert_eq!(
        holding.check(),
        Err(DefinitionError::DuplicateToolbarItem("undo"))
    );
    holding.tool.header = NO_ICON;
    assert_eq!(holding.check(), Err(DefinitionError::ToolbarIcon("undo")));
    assert_eq!(
        history::HISTORY.tool.header,
        [item("compress-history", "compress-history")]
    );
}

/// Every row that edits is refused, by what edits in it, inside a group too.
#[test]
fn a_row_that_edits_is_refused() {
    let refused: [(&'static [Row], &str); 13] = [
        (&[Row::Slider(SLIDER)], "brightness"),
        (
            &[Row::Choice {
                control: "mode",
                style: ChoiceStyle::List,
                end: &[],
            }],
            "mode",
        ),
        (
            &[Row::Toggle {
                control: "on",
                end: &[],
            }],
            "on",
        ),
        (
            &[Row::When {
                control: "mode",
                is: &["fast"],
                rows: &[GRAPH_ROW],
            }],
            "mode",
        ),
        (
            &[Row::Line {
                start: LineStart::Control("turn"),
                readouts: &[],
                end: &[],
            }],
            "turn",
        ),
        (
            &[Row::Custom {
                widget: Widget::Equalizer,
                controls: &["band"],
            }],
            "band",
        ),
        (
            &[Row::Preset {
                preset: "look",
                style: ChoiceStyle::List,
                end: &[],
            }],
            "look",
        ),
        (
            &[Row::Line {
                start: LineStart::None,
                readouts: &[],
                end: &[End::Picker("spot")],
            }],
            "pickers",
        ),
        // A line holding none still edits.
        (
            &[Row::Line {
                start: LineStart::None,
                readouts: &[],
                end: &[],
            }],
            "pickers",
        ),
        (
            &[Row::Reference {
                picker: "measure",
                values: &["lightness"],
                photo: "photo",
            }],
            "measure",
        ),
        (&[Row::PickWarnings { picker: "spot" }], "spot"),
        (&[Row::Computed(COMPUTED)], "level"),
        (
            &[Row::Group(Group {
                id: "more",
                kind: GroupKind::Collapsible,
                rows: &[Row::Toggle {
                    control: "on",
                    end: &[],
                }],
                ..Group::NONE
            })],
            "on",
        ),
    ];
    for (rows, by) in refused {
        assert_eq!(with(rows).check(), Err(DefinitionError::Edits(by)), "{by}");
    }
}

/// Its page is one untitled tab; its groups and settings each once, a collapsible group
/// holding no collapsible one; rows following a setting follow an option of one it has; its menus
/// are a tool's.
#[test]
fn its_page_is_one_untitled_tab_its_ids_once_and_its_menus_a_tool_s() {
    let mut titled = with(&[]);
    titled.tool.tabs = &[Tab {
        id: Some("main"),
        rows: &[],
    }];
    assert_eq!(titled.check(), Err(DefinitionError::Tabs));
    const ONE: Row = Row::Group(Group {
        id: "one",
        kind: GroupKind::Plain,
        rows: &[GRAPH_ROW],
        ..Group::NONE
    });
    let twice = with(&[ONE, ONE]);
    assert_eq!(twice.check(), Err(DefinitionError::DuplicateGroup("one")));
    let empty = with(&[Row::Group(Group {
        id: "empty",
        kind: GroupKind::Plain,
        rows: &[],
        ..Group::NONE
    })]);
    assert_eq!(empty.check(), Err(DefinitionError::EmptyGroup("empty")));
    let nested = with(&[Row::Group(Group {
        id: "outer",
        kind: GroupKind::Collapsible,
        rows: &[Row::Group(Group {
            id: "inner",
            kind: GroupKind::Collapsible,
            rows: &[],
            ..Group::NONE
        })],
        ..Group::NONE
    })]);
    assert_eq!(nested.check(), Err(DefinitionError::GroupInGroup("inner")));
    let settings = with(&[Row::Setting(GRAPH), Row::Setting(GRAPH)]);
    let twice = Err(DefinitionError::DuplicateSetting("graph"));
    assert_eq!(settings.check(), twice);
    let follows = Err(DefinitionError::SettingCondition("graph"));
    let unknown = with(&[Row::WhenSetting {
        setting: "graph",
        is: &["lines"],
        rows: &[GRAPH_ROW],
    }]);
    assert_eq!(unknown.check(), follows);
    let no_option = with(&[
        Row::Setting(GRAPH),
        Row::WhenSetting {
            setting: "graph",
            is: &["dots"],
            rows: &[GRAPH_ROW],
        },
    ]);
    assert_eq!(no_option.check(), follows);
    // Its own setting among the rows it hides, at any depth, would hide itself.
    let hides_itself = with(&[Row::WhenSetting {
        setting: "graph",
        is: &["lines"],
        rows: &[Row::Group(Group {
            id: "more",
            kind: GroupKind::Collapsible,
            rows: &[Row::Setting(GRAPH)],
            ..Group::NONE
        })],
    }]);
    assert_eq!(hides_itself.check(), follows);
    // Two settings, each among the rows the other hides, both at their defaults
    // hiding the other: neither ever shows.
    const LINES: SettingRow = SettingRow {
        id: "lines",
        ..GRAPH
    };
    let hidden = with(&[
        Row::WhenSetting {
            setting: "lines",
            is: &["lines"],
            rows: &[Row::Setting(GRAPH)],
        },
        Row::WhenSetting {
            setting: "graph",
            is: &["lines"],
            rows: &[Row::Setting(LINES)],
        },
    ]);
    assert_eq!(hidden.check(), Err(DefinitionError::Hidden("lines")));
    // One shown outside any condition, the other among the rows it hides, beside the
    // rows that follow it: both show where those rows do.
    let shown = with(&[
        Row::Setting(GRAPH),
        Row::WhenSetting {
            setting: "graph",
            is: &["lines"],
            rows: &[
                Row::Setting(LINES),
                Row::WhenSetting {
                    setting: "lines",
                    is: &["lines"],
                    rows: &[GRAPH_ROW],
                },
            ],
        },
    ]);
    assert_eq!(shown.check(), Ok(()));
    // A lone tab draws no tab strip, so a setting on it shows beside the rows after it.
    let mut beside = with(&[Row::Setting(GRAPH)]);
    beside.tool.after = &[Row::WhenSetting {
        setting: "graph",
        is: &["lines"],
        rows: &[GRAPH_ROW],
    }];
    assert_eq!(beside.check(), Ok(()));
    let mut menus = with(&[]);
    const TWICE: &[MenuItem] = &[
        option(Section::HISTORY, 100, "compress-history"),
        option(Section::HISTORY, 200, "compress-history"),
    ];
    menus.tool.menus = TWICE;
    let listed_twice = Err(DefinitionError::DuplicateMenuItem("compress-history"));
    assert_eq!(menus.check(), listed_twice);
}

/// Declared words for a choice of two, Bars and a name.
const SHOWN: crate::SettingWords = crate::SettingWords {
    label: "sample-graph",
    full: None,
    promise: Some("sample-graph-tip"),
    options: &[Word::Message("sample-bars"), Word::Name("RGB")],
};

/// GRAPH kept under a key of its own, with its words declared.
const KEYED: SettingRow = SettingRow {
    key: Some("sample.view.graph"),
    words: Some(&SHOWN),
    ..GRAPH
};

/// A utility's setting may name its key in full, dotted snake_case, and declare its
/// words, one for each option; a processing tool's may do neither.
#[test]
fn a_utility_s_setting_names_its_key_in_full_with_its_words() {
    assert_eq!(with(&[Row::Setting(KEYED)]).check(), Ok(()));
    const SPACED: SettingRow = SettingRow {
        key: Some("sample.View"),
        ..KEYED
    };
    let bad_key = Err(DefinitionError::Key("sample.View"));
    assert_eq!(with(&[Row::Setting(SPACED)]).check(), bad_key);
    const ONE: crate::SettingWords = crate::SettingWords {
        options: &[Word::Message("sample-bars")],
        ..SHOWN
    };
    const SHORT: SettingRow = SettingRow {
        words: Some(&ONE),
        ..KEYED
    };
    let short = Err(DefinitionError::SettingWords("graph"));
    assert_eq!(with(&[Row::Setting(SHORT)]).check(), short);
    // A boolean names No and Yes, or nothing, as a toggle.
    const NO_YES: crate::SettingWords = crate::SettingWords {
        options: &[Word::Message("no"), Word::Message("yes")],
        ..SHOWN
    };
    const ON: SettingRow = SettingRow {
        id: "on",
        kind: ControlKind::Bool { default: false },
        words: Some(&NO_YES),
        ..KEYED
    };
    assert!(ON.no_or_yes());
    assert!(!GRAPH.no_or_yes());
    assert_eq!(with(&[Row::Setting(ON)]).check(), Ok(()));
}

/// A number kept under a key, as Export's width.
const WIDE: SettingRow = SettingRow {
    id: "wide",
    kind: ControlKind::Number {
        min: 0.0,
        max: 100.0,
        step: 1.0,
        default: 0.0,
    },
    decimals: 0,
    track: Track::Plain,
    key: Some("sample.size.wide"),
    words: None,
    end: &[],
};
const HIGH: SettingRow = SettingRow {
    id: "high",
    key: Some("sample.size.high"),
    ..WIDE
};
const DEEP: SettingRow = SettingRow {
    id: "deep",
    key: Some("sample.size.deep"),
    ..WIDE
};

/// `setting` as a field, with `before` before it.
const fn field(setting: SettingRow, before: Option<crate::Separator>) -> crate::Field {
    crate::Field {
        of: crate::FieldOf::Setting(setting),
        before,
        unit: Some(crate::Unit::Pixels),
    }
}

/// A line of `fields`.
fn fields(fields: &[crate::Field]) -> UtilityDefinition {
    with(Box::leak(Box::new([Row::Fields(crate::Fields {
        id: "size",
        words: "sample-size",
        labelled: false,
        controls: &[],
        fields: Box::leak(fields.into()),
    })])))
}

/// A line of fields holds two or three number settings under keys, each once among the
/// utility's settings, a separator before each but the first (decision 107).
#[test]
fn a_line_of_fields_holds_two_or_three_number_settings_under_keys() {
    use crate::Separator::{At, Times};
    let refused = Err(DefinitionError::Fields("size"));
    let two = [field(WIDE, None), field(HIGH, Some(Times))];
    assert_eq!(fields(&two).check(), Ok(()));
    let three = [
        field(WIDE, None),
        field(HIGH, Some(Times)),
        field(DEEP, Some(At)),
    ];
    assert_eq!(fields(&three).check(), Ok(()));
    // One field, or four.
    assert_eq!(fields(&[field(WIDE, None)]).check(), refused);
    const FOURTH: SettingRow = SettingRow {
        id: "fourth",
        key: Some("sample.size.fourth"),
        ..WIDE
    };
    let four = [
        field(WIDE, None),
        field(HIGH, Some(Times)),
        field(DEEP, Some(At)),
        field(FOURTH, Some(At)),
    ];
    assert_eq!(fields(&four).check(), refused);
    // A setting that is no number.
    let choice = SettingRow {
        key: Some("sample.size.graph"),
        ..GRAPH
    };
    let not_number = [field(WIDE, None), field(choice, Some(Times))];
    assert_eq!(fields(&not_number).check(), refused);
    // A separator missing before the second, or one before the first.
    let missing = [field(WIDE, None), field(HIGH, None)];
    assert_eq!(fields(&missing).check(), refused);
    let leading = [field(WIDE, Some(Times)), field(HIGH, Some(Times))];
    assert_eq!(fields(&leading).check(), refused);
    // A setting twice, in the line or beside it.
    let twice = [field(WIDE, None), field(WIDE, Some(Times))];
    assert_eq!(fields(&twice).check(), refused);
    let mut beside = fields(&two);
    beside.tool.after = &[Row::Setting(WIDE)];
    let again = Err(DefinitionError::DuplicateSetting("wide"));
    assert_eq!(beside.check(), again);
    // A setting kept under no key.
    let keyless = SettingRow { key: None, ..HIGH };
    let unkept = [field(WIDE, None), field(keyless, Some(Times))];
    assert_eq!(fields(&unkept).check(), refused);
    // A value worked out, which only a processing tool does.
    let worked = crate::Field {
        of: crate::FieldOf::Worked {
            id: "high",
            refusals: &[],
        },
        ..field(HIGH, Some(Times))
    };
    assert_eq!(fields(&[field(WIDE, None), worked]).check(), refused);
}

/// A utility holds each fact once among its facts, in its groups or out of them, and
/// gives a tooltip only to a group of its page (decision 110).
#[test]
fn a_utility_s_facts_are_each_once_and_its_tips_its_groups() {
    const MAKE: Row = Row::Fact(crate::Fact {
        id: "make",
        shown: true,
        cut: crate::Cut::End,
        end: None,
    });
    const CAMERA: Row = Row::Group(Group {
        id: "camera",
        kind: GroupKind::Collapsible,
        rows: &[MAKE],
        ..Group::NONE
    });
    let mut tipped = with(&[CAMERA]);
    tipped.tips = &[("camera", "sample-camera-tip")];
    tipped.rows_shown = true;
    assert_eq!(tipped.check(), Ok(()));
    let twice = with(&[CAMERA, MAKE]);
    assert_eq!(twice.check(), Err(DefinitionError::DuplicateFact("make")));
    let mut unknown = with(&[CAMERA]);
    unknown.tips = &[("lens", "sample-lens-tip")];
    assert_eq!(unknown.check(), Err(DefinitionError::UnknownTitle("lens")));
    assert_eq!(
        crate::messages::of_utility(&tipped),
        [
            "tool-sample-rows-shown",
            "sample-camera-tip",
            "tool-sample-collapsible-camera",
            "tool-sample-fact-make-label",
            "tool-sample-fact-make-tag",
            "tool-sample-fact-make-none",
        ]
    );
}

/// A utility declares no options group, until one needs it (decision 100).
#[test]
fn a_utility_declares_no_options_group() {
    const ROWS: &[Row] = &[Row::Group(Group {
        id: "more",
        kind: GroupKind::Options,
        rows: &[Row::Setting(GRAPH)],
        ..Group::NONE
    })];
    assert_eq!(
        with(ROWS).check(),
        Err(DefinitionError::UtilityOptions("more"))
    );
}

/// A utility's group carries no buttons on its header, which its page never draws
/// (decision 100).
#[test]
fn a_utility_s_group_carries_no_end_items() {
    const ROWS: &[Row] = &[Row::Group(Group {
        id: "more",
        kind: GroupKind::Collapsible,
        rows: &[Row::Setting(GRAPH)],
        ends: &[End::Compute(ComputeEnd {
            id: "fit",
            face: Face::Icon(ButtonIcon::Straighten),
            unported: false,
            computed: &[],
        })],
    })];
    assert_eq!(with(ROWS).check(), Err(DefinitionError::GroupEnd("more")));
}

/// Its titles and the groups open at first are its page's own.
#[test]
fn its_titles_and_open_groups_are_its_page_s() {
    const ROWS: &[Row] = &[
        Row::Group(Group {
            id: "first",
            kind: GroupKind::Plain,
            rows: &[GRAPH_ROW],
            ..Group::NONE
        }),
        Row::Group(Group {
            id: "more",
            kind: GroupKind::Collapsible,
            rows: &[Row::Setting(GRAPH)],
            ..Group::NONE
        }),
    ];
    let mut titled = with(ROWS);
    titled.titles = &[("first", "sample-first"), ("more", "sample-more")];
    titled.open = &["more"];
    assert_eq!(titled.check(), Ok(()));
    assert_eq!(titled.title("first", GroupKind::Plain), "sample-first");
    assert_eq!(titled.title("more", GroupKind::Collapsible), "sample-more");
    assert!(titled.opens("more"));
    let plain = with(ROWS);
    assert_eq!(
        plain.title("first", GroupKind::Plain),
        "tool-sample-group-first"
    );
    assert_eq!(
        plain.title("more", GroupKind::Collapsible),
        "tool-sample-collapsible-more"
    );
    assert!(!plain.opens("more"));
    let mut unknown = with(ROWS);
    unknown.titles = &[("last", "sample-last")];
    assert_eq!(unknown.check(), Err(DefinitionError::UnknownTitle("last")));
    let mut twice = with(ROWS);
    twice.titles = &[("more", "sample-more"), ("more", "sample-other")];
    assert_eq!(twice.check(), Err(DefinitionError::DuplicateTitle("more")));
    // A plain group is always open, so never opens at first.
    let mut plain_open = with(ROWS);
    plain_open.open = &["first"];
    assert_eq!(
        plain_open.check(),
        Err(DefinitionError::UnknownTitle("first"))
    );
    // A group with no rows yet is a placeholder, drawn closed: it may be on the page,
    // but never open at first.
    const PLACEHOLDER: &[Row] = &[Row::Group(Group {
        id: "later",
        kind: GroupKind::Collapsible,
        rows: &[],
        ..Group::NONE
    })];
    assert_eq!(with(PLACEHOLDER).check(), Ok(()));
    let mut empty = with(PLACEHOLDER);
    empty.open = &["later"];
    assert_eq!(empty.check(), Err(DefinitionError::OpensEmpty("later")));
    // A title is found by its id alone, so two groups never share one, whatever their
    // kinds.
    let shared = with(&[
        Row::Group(Group {
            id: "more",
            kind: GroupKind::Plain,
            rows: &[GRAPH_ROW],
            ..Group::NONE
        }),
        Row::Group(Group {
            id: "more",
            kind: GroupKind::Collapsible,
            rows: &[Row::Setting(GRAPH)],
            ..Group::NONE
        }),
    ]);
    assert_eq!(shared.check(), Err(DefinitionError::DuplicateGroup("more")));
}

/// Every key a utility's setting names in full is a setting of the settings schema
/// (decision 93), so a key there is never misspelt here: an id its parser reads, never
/// a table that only holds settings.
#[test]
fn every_key_a_utility_names_is_in_the_settings_schema() {
    const SCHEMA: &str = include_str!("../../../../data/settings.schema.toml");
    let schema = apertrust_base::settings::codegen::parse(SCHEMA, "settings.schema.toml");
    let schema = schema.unwrap_or_else(|errors| panic!("the schema: {}", errors.len()));
    let ids: std::collections::BTreeSet<&str> = schema.ids().collect();
    fn keys(rows: &[Row], into: &mut Vec<&'static str>) {
        for row in rows {
            into.extend(row.setting_rows().filter_map(|setting| setting.key));
            keys(row.rows(), into);
        }
    }
    let mut named = Vec::new();
    for utility in UTILITIES {
        let tool = &utility.tool;
        for rows in [tool.before, tool.tabs[0].rows, tool.after] {
            keys(rows, &mut named);
        }
    }
    let declared = |key: &str| ids.contains(key);
    let missing: Vec<&str> = named.into_iter().filter(|key| !declared(key)).collect();
    assert!(missing.is_empty(), "not in the schema: {missing:?}");
    assert!(declared("export.format") && !declared("export.formats"));
    // A table that only holds settings is none.
    assert!(!declared("export") && !declared("export.jpeg"));
}
