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
use crate::ProcessingTool;
use crate::definition::{ActionEnd, ChoiceStyle, Control, Face, Reset, Tab, ToolDefinition, Track};
use crate::testing::Sample;

#[test]
fn a_definition_implies_its_messages_in_the_scheme() {
    assert_eq!(
        of(Sample.definition()),
        [
            "tool-sample-title",
            "tool-sample-description",
            "tool-sample-enable",
            "tool-sample-tab-grain",
            "tool-sample-tab-shape",
            "tool-sample-group-grain",
            "tool-sample-group-measure",
            "tool-sample-collapsible-midtones",
            // A quad's picker takes its slider's label, and an area's needs no
            // sentence of its own.
            "tool-sample-picker-brightness-full",
            "tool-sample-picker-brightness-promise",
            "tool-sample-picker-spread-label",
            "tool-sample-picker-spread-full",
            "tool-sample-picker-spread-promise",
            "tool-sample-picker-spread-what",
            "tool-sample-picker-spread-what-touch",
            "tool-sample-picker-show-label",
            "tool-sample-picker-show-full",
            "tool-sample-picker-show-promise",
            "tool-sample-picker-show-what",
            "tool-sample-picker-show-what-touch",
            "tool-sample-control-brightness-label",
            "tool-sample-control-brightness-full",
            "tool-sample-control-brightness-promise",
            "tool-sample-control-grain-label",
            "tool-sample-control-grain-full",
            "tool-sample-control-grain-promise",
            "tool-sample-control-size-label",
            "tool-sample-control-size-full",
            "tool-sample-control-size-promise",
            "tool-sample-control-size-option-fine",
            "tool-sample-control-size-option-medium",
            "tool-sample-control-size-option-coarse",
            "tool-sample-control-method-label",
            "tool-sample-control-method-full",
            "tool-sample-control-method-promise",
            "tool-sample-control-method-option-even",
            "tool-sample-control-method-option-biased",
            "tool-sample-control-method-option-film",
            "tool-sample-control-method-option-camera",
            "tool-sample-control-bias-label",
            "tool-sample-control-bias-full",
            "tool-sample-control-bias-promise",
            "tool-sample-control-coarseness-label",
            "tool-sample-control-coarseness-full",
            "tool-sample-control-coarseness-promise",
            "tool-sample-control-sum-label",
            "tool-sample-control-sum-full",
            "tool-sample-control-sum-promise",
            "tool-sample-control-difference-label",
            "tool-sample-control-difference-full",
            "tool-sample-control-difference-promise",
            "tool-sample-preset-look-label",
            "tool-sample-preset-look-full",
            "tool-sample-preset-look-promise",
            "tool-sample-preset-look-option-untouched",
            "tool-sample-preset-look-option-grainy",
            "tool-sample-preset-look-option-camera",
            "unit-ev",
            "unit-percent",
            "preset-custom",
        ]
    );
}

#[test]
fn a_row_with_words_of_its_own_implies_them_once() {
    static CONTROLS: &[Control] = &[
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
        Control::number("sigma_r", (0.0, 1.0), 0.01, 0.5, None),
    ];
    static ROWS: &[Row] = &[
        Row::Choice {
            control: "mode",
            style: ChoiceStyle::List,
            end: &[],
        },
        Row::When {
            control: "mode",
            is: &["bilateral"],
            rows: &[Row::Slider(Slider::new("sigma_r"))],
        },
        Row::When {
            control: "mode",
            is: &["laplacian"],
            rows: &[Row::Slider(Slider::new("sigma_r").label("highlights"))],
        },
        Row::When {
            control: "mode",
            is: &["neural"],
            rows: &[Row::Slider(Slider::new("sigma_r").label("highlights"))],
        },
    ];
    static LOCAL_CONTRAST: ProcessingDefinition = ProcessingDefinition {
        tool: ToolDefinition {
            id: "bilat",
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
            header: &[],
            toolbar: &[],
            cursors: &[],
            well: &[],
            shortcuts: &[],
            lives: crate::Lives::ToolsPanel,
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
    LOCAL_CONTRAST.check().unwrap();
    let ids = of(&LOCAL_CONTRAST);
    let words = row_words("bilat", "sigma_r", "highlights");
    assert_eq!(
        words,
        [
            "tool-bilat-control-sigma_r-as-highlights-label",
            "tool-bilat-control-sigma_r-as-highlights-full",
            "tool-bilat-control-sigma_r-as-highlights-promise",
        ]
    );
    assert_eq!(&ids[3..6], words);
    // The control's own words stay, for the CLI and MCP.
    assert!(ids.contains(&label("bilat", "sigma_r")));
    assert_eq!(ids.len(), 3 + 3 + 3 + 3 + 3);
}

#[test]
fn a_tool_s_setting_implies_its_words_and_options() {
    static CONTROLS: &[Control] = &[Control::number("amount", (0.0, 1.0), 0.01, 0.0, None)];
    static CHECKER: ProcessingDefinition = ProcessingDefinition {
        tool: ToolDefinition {
            id: "mixer",
            tabs: &[Tab {
                id: None,
                rows: &[Row::Slider(Slider::new("amount"))],
            }],
            before: &[],
            after: &[Row::Setting(SettingRow {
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
            })],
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
            lives: crate::Lives::ToolsPanel,
        },
        version: 1,
        layers: false,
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
    CHECKER.check().unwrap();
    assert_eq!(
        of(&CHECKER),
        [
            "tool-mixer-title",
            "tool-mixer-description",
            "tool-mixer-enable",
            "tool-mixer-setting-chart-label",
            "tool-mixer-setting-chart-full",
            "tool-mixer-setting-chart-promise",
            "tool-mixer-setting-chart-option-classic",
            "tool-mixer-setting-chart-option-passport",
            "tool-mixer-control-amount-label",
            "tool-mixer-control-amount-full",
            "tool-mixer-control-amount-promise",
        ]
    );

    // A picker whose words follow the chart: a promise and a hint per option in place
    // of its promise, and a tooltip for each of the chart's options (decision 88).
    static PICKER: crate::Picker = crate::Picker {
        id: "amount",
        operation: "mixer",
        kind: crate::PickerKind::Area,
        denoise: false,
        output: false,
        space: crate::Space::Operation,
        keep: false,
        writes: &["amount"],
        settings: &["chart"],
        words_by: Some("chart"),
        once: None,
        icon: None,
    };
    static QUAD: &[Tab] = &[Tab {
        id: None,
        rows: &[Row::Slider(
            Slider::new("amount").end(crate::End::Picker("amount")),
        )],
    }];
    let following = ProcessingDefinition {
        tool: ToolDefinition {
            tabs: QUAD,
            ..CHECKER.tool
        },
        pickers: std::slice::from_ref(&PICKER),
        ..CHECKER
    };
    following.check().unwrap();
    assert_eq!(
        of(&following),
        [
            "tool-mixer-title",
            "tool-mixer-description",
            "tool-mixer-enable",
            "tool-mixer-setting-chart-label",
            "tool-mixer-setting-chart-full",
            "tool-mixer-setting-chart-promise",
            "tool-mixer-setting-chart-option-classic",
            "tool-mixer-setting-chart-option-passport",
            "tool-mixer-setting-chart-option-classic-promise",
            "tool-mixer-setting-chart-option-passport-promise",
            "tool-mixer-picker-amount-promise-classic",
            "tool-mixer-picker-amount-hint-classic",
            "tool-mixer-picker-amount-promise-passport",
            "tool-mixer-picker-amount-hint-passport",
            "tool-mixer-control-amount-label",
            "tool-mixer-control-amount-full",
            "tool-mixer-control-amount-promise",
        ]
    );
}

#[test]
fn an_action_implies_its_words() {
    static CONTROLS: &[Control] = &[Control::number("white", (0.0, 1.0), 0.01, 0.5, None)];
    static LEVELS: ProcessingDefinition = ProcessingDefinition {
        tool: ToolDefinition {
            id: "levels",
            tabs: &[Tab {
                id: None,
                rows: &[
                    Row::Slider(Slider::new("white")),
                    Row::Line {
                        start: LineStart::None,
                        readouts: &[],
                        end: &[End::Action(ActionEnd {
                            id: "auto_tune",
                            face: Face::Text,
                            menu: &[],
                            reads: &[],
                            unported: true,
                        })],
                    },
                ],
            }],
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
            lives: crate::Lives::ToolsPanel,
        },
        version: 1,
        layers: false,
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
    LEVELS.check().unwrap();
    assert_eq!(
        of(&LEVELS),
        [
            "tool-levels-title",
            "tool-levels-description",
            "tool-levels-enable",
            "tool-levels-action-auto_tune-label",
            "tool-levels-action-auto_tune-full",
            "tool-levels-action-auto_tune-promise",
            "tool-levels-control-white-label",
            "tool-levels-control-white-full",
            "tool-levels-control-white-promise",
        ]
    );
}

/// A cursor implies how to use it unless its picker's words, following a setting, say so,
/// and its name unless it is a picker's, which its picker's label names.
#[test]
fn a_cursor_implies_its_words() {
    let balance = of(crate::processing::white_balance::WhiteBalance.definition());
    assert!(
        balance
            .iter()
            .any(|id| id == "tool-white_balance-cursor-spot-how")
    );
    assert!(
        !balance
            .iter()
            .any(|id| id == "tool-white_balance-cursor-spot")
    );
    let exposure = of(crate::processing::exposure::Exposure.definition());
    assert!(
        !exposure
            .iter()
            .any(|id| id.starts_with("tool-exposure-cursor-exposure"))
    );
    let equalizer = of(crate::processing::tone_equalizer::ToneEqualizer.definition());
    for id in [
        "tool-tone_equalizer-cursor-adjust_on_the_photo",
        "tool-tone_equalizer-cursor-adjust_on_the_photo-how",
    ] {
        assert!(equalizer.iter().any(|found| found == id), "{id}");
    }
}

/// A preset row that takes typed text implies the words of each of its refusals, and one
/// that says its own Custom implies those words.
#[test]
fn a_preset_row_implies_its_refusals_and_its_own_custom() {
    use crate::testing::{Follow, Following};
    let ids = of(Following(Follow::Look).definition());
    for id in [
        "tool-sample-preset-look-refused-number",
        "tool-sample-preset-look-custom",
    ] {
        assert!(ids.iter().any(|found| found == id), "{id} in {ids:?}");
    }
    let plain = of(Sample.definition());
    assert!(
        !plain
            .iter()
            .any(|id| id == "tool-sample-preset-look-custom"),
        "{plain:?}"
    );
}

/// A line of fields implies its words, each worked field's name, promise and refusals and
/// the unit its fields show.
#[test]
fn a_line_of_worked_fields_implies_its_words_and_unit() {
    use crate::testing::{Follow, Following};
    let ids = of(Following(Follow::Worked).definition());
    for id in [
        "tool-sample-amounts",
        "tool-sample-worked-total",
        "tool-sample-worked-total-promise",
        "tool-sample-worked-left",
        "tool-sample-worked-left-promise",
        "tool-sample-worked-total-refused-whole",
        "tool-sample-worked-total-refused-range",
        "tool-sample-worked-left-refused-whole",
        "tool-sample-worked-left-refused-range",
    ] {
        assert!(ids.iter().any(|found| found == id), "{id} in {ids:?}");
    }
}

#[test]
fn a_group_s_title_follows_its_kind_and_an_options_group_s_is_a_collapsible_one() {
    assert_eq!(
        group_title("sample", "details", GroupKind::Plain),
        "tool-sample-group-details"
    );
    for kind in [GroupKind::Collapsible, GroupKind::Options] {
        assert_eq!(
            group_title("sample", "details", kind),
            "tool-sample-collapsible-details",
            "{kind:?}"
        );
    }
}
