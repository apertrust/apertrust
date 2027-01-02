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

use apertrust_operations::OPERATIONS;
use apertrust_plugin::{
    Domain, ImageDesc, Kernel, Manifest, Param, PrepareError, Prepared, Schema, Slot, Value,
};

use super::*;
use crate::definition::{
    AdjustDef, End, Gesture, LineStart, OperationReadout, Picker, PickerKind, ProcessingDefinition,
    Reset, Row, Slider, Tab, ToolDefinition, ViewEnd,
};
use crate::mapping::Mapping;
use crate::testing::{self, Sample};

/// A tool with one control, owning `owns`, whose binding sets `sets` whenever the
/// control is off its default.
struct Fake {
    definition: &'static ProcessingDefinition,
    owns: &'static [Owned],
    sets: Vec<Setting>,
    /// The controls it says act on nothing at its defaults.
    unavailable: &'static [&'static str],
    /// Whether it runs only while its binding sets it, as Levels' does.
    plans_itself: bool,
}

impl ProcessingTool for Fake {
    fn definition(&self) -> &'static ProcessingDefinition {
        self.definition
    }

    fn owns(&self) -> &'static [Owned] {
        self.owns
    }

    fn available(&self, control: &str, _: &Controls, _: &ImageContext) -> bool {
        !self.unavailable.contains(&control)
    }

    fn planned_while_on(&self) -> bool {
        !self.plans_itself
    }

    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        if values.is_empty() {
            Vec::new()
        } else {
            self.sets.clone()
        }
    }
}

fn fake(id: &'static str, owns: &[Owned], sets: Vec<Setting>) -> Fake {
    static CONTROLS: &[Control] = &[Control::number("amount", (0.0, 1.0), 0.01, 0.0, None)];
    static TABS: &[Tab] = &[Tab {
        id: None,
        rows: &[Row::Slider(Slider::new("amount"))],
    }];
    Fake {
        definition: Box::leak(Box::new(ProcessingDefinition {
            tool: ToolDefinition {
                id,
                tabs: TABS,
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
        })),
        owns: Box::leak(owns.into()),
        sets,
        unavailable: &[],
        plans_itself: false,
    }
}

#[test]
fn a_sweep_never_tries_an_option_not_ported() {
    let method = Sample.definition().control("method").unwrap();
    // Even, biased and camera, whichever photo lists it (decision 30); film, which
    // darktable lists, is not ported.
    assert_eq!(
        sweep_values(method),
        [
            ControlValue::Choice(0),
            ControlValue::Choice(1),
            ControlValue::Choice(3)
        ]
    );
    let size = Sample.definition().control("size").unwrap();
    assert_eq!(sweep_values(size).len(), 3);
}

#[test]
fn the_sample_tool_holds_against_the_built_in_operations() {
    let (accepted, rejected) = accept(&[&Sample], OPERATIONS);
    assert_eq!(accepted.len(), 1);
    assert!(rejected.is_empty(), "{rejected:?}");
    let problems = sweep(&Sample, OPERATIONS, &testing::image());
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn a_parameter_has_one_owner_and_must_exist() {
    let second = fake("second", &[Owned::new("exposure", "exposure")], Vec::new());
    let unknown = fake(
        "unknown",
        &[Owned::new("no_such_operation", "distortion")],
        Vec::new(),
    );
    let no_param = fake("no_param", &[Owned::new("exposure", "gamma")], Vec::new());
    let twice = fake(
        "twice",
        &[
            Owned::new("vignette", "unbound"),
            Owned::new("vignette", "unbound"),
        ],
        Vec::new(),
    );
    let (accepted, rejected) = accept(
        &[&Sample, &second, &unknown, &no_param, &twice, &Sample],
        OPERATIONS,
    );
    assert_eq!(accepted.len(), 1);
    let errors: Vec<_> = rejected.iter().map(|r| (r.tool, &r.error)).collect();
    assert_eq!(
        errors,
        [
            (
                "second",
                &ToolError::OwnedTwice {
                    operation: "exposure",
                    param: "exposure",
                    owner: "sample"
                }
            ),
            ("unknown", &ToolError::UnknownOperation("no_such_operation")),
            (
                "no_param",
                &ToolError::UnknownParam {
                    operation: "exposure",
                    param: "gamma"
                }
            ),
            (
                "twice",
                &ToolError::OwnedTwice {
                    operation: "vignette",
                    param: "unbound",
                    owner: "twice"
                }
            ),
            ("sample", &ToolError::Duplicate("sample")),
        ]
    );
}

/// A parameter has one owner at each instance of its operation (decision 140): one tool
/// may own it at two, as Stacked does, and another tool owning it at one of them is
/// refused, while one owning it at a third is not; a binding sets an instance's only
/// where its tool owns it there.
#[test]
fn a_parameter_has_one_owner_at_each_instance() {
    let top = Owned::new("rgbcurve", "curve_nodes_0_1_y");
    let second = fake("second", &[top.at_instance(1)], Vec::new());
    let third = fake("third", &[top.at_instance(2)], Vec::new());
    let (accepted, rejected) = accept(&[&testing::Stacked, &second, &third], OPERATIONS);
    let accepted: Vec<_> = (accepted.iter())
        .map(|tool| tool.definition().tool.id)
        .collect();
    assert_eq!(accepted, ["stacked", "third"]);
    let errors: Vec<_> = rejected.iter().map(|r| (r.tool, &r.error)).collect();
    let owned_twice = ToolError::OwnedTwice {
        operation: "rgbcurve",
        param: "curve_nodes_0_1_y",
        owner: "stacked",
    };
    assert_eq!(errors, [("second", &owned_twice)]);
    let value = Value::Float(0.5);
    let at = |instance| {
        Setting::new("rgbcurve", "curve_nodes_0_1_y", value.clone()).at_instance(instance)
    };
    assert_eq!(setting(&third, OPERATIONS, &at(2)), Ok(()));
    assert_eq!(
        setting(&third, OPERATIONS, &at(0)),
        Err(ToolError::NotOwned {
            operation: "rgbcurve",
            param: "curve_nodes_0_1_y"
        })
    );
}

/// Two tools' auto adjusts exclude each other both ways, whichever comes first, and a
/// hand-back sets an option of a choice the other tool has (decision 143): one side alone
/// is refused, as is a hand-back of a number or of a control the other lacks.
#[test]
fn an_exclusion_holds_both_ways_and_a_hand_back_an_option_of_the_other_s() {
    use crate::definition::{Excluded, HandBack};
    use crate::testing::{Leveling, Lifting};
    // `tool` excluding `excludes`, its hand-back setting `control` where given.
    let excluding =
        |tool: &dyn ProcessingTool, excludes: &'static str, control: Option<&'static str>| {
            let hand_back = control.map(|control| HandBack {
                control,
                option: "from_lifting",
                ends: "handed_over",
            });
            let excluded = Excluded {
                tool: excludes,
                hand_back,
            };
            Fake {
                definition: Box::leak(Box::new(ProcessingDefinition {
                    auto_adjust_excludes: Box::leak(Box::new([excluded])),
                    ..*tool.definition()
                })),
                owns: tool.owns(),
                sets: Vec::new(),
                unavailable: &[],
                plans_itself: false,
            }
        };
    let ids = |tools: &[&dyn ProcessingTool]| {
        let (accepted, rejected) = accept(tools, OPERATIONS);
        let accepted: Vec<_> = (accepted.iter())
            .map(|tool| tool.definition().tool.id)
            .collect();
        let rejected: Vec<_> = rejected.into_iter().map(|r| (r.tool, r.error)).collect();
        (accepted, rejected)
    };
    let lifting = excluding(&Lifting, "leveling", None);
    let leveling = excluding(&Leveling, "lifting", None);
    assert_eq!(ids(&[&lifting, &leveling]).1, []);
    // One side alone, in either order.
    let one_sided = |other| ToolError::AutoAdjustOneSided(other);
    assert_eq!(
        ids(&[&lifting, &Leveling]),
        (vec!["lifting"], vec![("leveling", one_sided("lifting"))])
    );
    assert_eq!(
        ids(&[&Leveling, &lifting]),
        (vec!["leveling"], vec![("lifting", one_sided("leveling"))])
    );
    // A hand-back of Leveling's number, or of a control it lacks, either side first.
    for control in ["level", "missing"] {
        let handing = excluding(&Lifting, "leveling", Some(control));
        let refused = ToolError::HandBack {
            tool: "leveling",
            control,
            option: "from_lifting",
        };
        assert_eq!(
            ids(&[&handing, &leveling]).1,
            [("leveling", refused.clone())]
        );
        assert_eq!(ids(&[&leveling, &handing]).1, [("lifting", refused)]);
    }
}

#[test]
fn a_picker_reads_an_operation_its_tool_drives_a_mosaic_as_it_is() {
    // A tool owning `owns` with one picker on its slider's quad.
    let picking = |owns: &[Owned], picker: Picker| {
        let mut tool = fake("picking", owns, Vec::new());
        tool.definition = Box::leak(Box::new(ProcessingDefinition {
            tool: ToolDefinition {
                tabs: Box::leak(Box::new([Tab {
                    id: None,
                    rows: Box::leak(Box::new([Row::Slider(
                        Slider::new("amount").end(End::Picker(picker.id)),
                    )])),
                }])),
                ..tool.definition.tool
            },
            pickers: Box::leak(Box::new([picker])),
            ..*tool.definition
        }));
        let (_, rejected) = accept(&[&tool], OPERATIONS);
        rejected.into_iter().map(|r| r.error).collect::<Vec<_>>()
    };
    let exposure = [Owned::new("exposure", "exposure")];
    let pick = Picker {
        id: "pick",
        operation: "exposure",
        kind: PickerKind::PointArea,
        denoise: true,
        output: true,
        space: Space::Hsl,
        keep: false,
        writes: &["amount"],
        settings: &[],
        words_by: None,
        once: None,
        icon: None,
    };
    assert_eq!(picking(&exposure, pick), []);
    let elsewhere = Picker {
        operation: "grain",
        ..pick
    };
    assert_eq!(
        picking(&exposure, elsewhere),
        [ToolError::PickerOperation {
            picker: "pick",
            operation: "grain"
        }]
    );
    // White Balance's: the mosaic, per CFA colour, as it is.
    let temperature = [Owned::new("temperature", "red")];
    let spot = Picker {
        operation: "temperature",
        denoise: false,
        space: Space::Operation,
        ..pick
    };
    assert_eq!(picking(&temperature, spot), []);
    for wrong in [
        Picker {
            denoise: true,
            ..spot
        },
        Picker {
            space: Space::Lch,
            ..spot
        },
    ] {
        assert_eq!(
            picking(&temperature, wrong),
            [ToolError::PickerMosaic("pick")]
        );
    }
}

/// An Adjust photo mode puts on the photo the controls of an operation its tool owns a
/// parameter of (decision 124).
#[test]
fn an_adjust_photo_mode_is_of_an_operation_its_tool_drives() {
    let adjusting = |operation: &'static str| {
        let mut tool = fake(
            "adjusting",
            &[Owned::new("exposure", "exposure")],
            Vec::new(),
        );
        tool.definition = Box::leak(Box::new(ProcessingDefinition {
            adjust: Box::leak(Box::new([AdjustDef {
                id: "level",
                operation,
                view: None,
                gestures: &[],
                secondary: &[],
                guides: None,
                level_grid: false,
                reads: None,
                scroll: false,
            }])),
            ..*tool.definition
        }));
        let (_, rejected) = accept(&[&tool], OPERATIONS);
        rejected.into_iter().map(|r| r.error).collect::<Vec<_>>()
    };
    assert_eq!(adjusting("exposure"), []);
    assert_eq!(
        adjusting("grain"),
        [ToolError::AdjustOperation {
            mode: "level",
            operation: "grain"
        }]
    );
}

/// An Adjust photo mode that reads measures its own operation at places: a readout its
/// operation's manifest lists as taking them, never a whole-image one or another
/// operation's (decision 139).
#[test]
fn a_reading_mode_reads_its_operation_at_places() {
    let reading = |operation: &'static str, readout: &'static str| {
        let owns = [
            Owned::new("toneequal", "noise"),
            Owned::new("exposure", "exposure"),
        ];
        let mut tool = fake("reading", &owns, Vec::new());
        tool.definition = Box::leak(Box::new(ProcessingDefinition {
            adjust: Box::leak(Box::new([AdjustDef {
                id: "adjust_on_the_photo",
                operation,
                view: None,
                gestures: &[Gesture::Click],
                secondary: &[],
                guides: None,
                level_grid: false,
                reads: Some(readout),
                scroll: true,
            }])),
            ..*tool.definition
        }));
        let (_, rejected) = accept(&[&tool], OPERATIONS);
        rejected.into_iter().map(|r| r.error).collect::<Vec<_>>()
    };
    let refused = |readout, operation| ToolError::ModeReadout {
        mode: "adjust_on_the_photo",
        readout,
        operation,
    };
    assert_eq!(reading("toneequal", "mask_at"), []);
    // A whole-image readout, of no places.
    assert_eq!(
        reading("toneequal", "mask_histogram"),
        [refused("mask_histogram", "toneequal")]
    );
    // Another operation's, though the tool owns both.
    assert_eq!(
        reading("exposure", "mask_at"),
        [refused("mask_at", "exposure")]
    );
    assert_eq!(
        reading("toneequal", "zone_at"),
        [refused("zone_at", "toneequal")]
    );
}

/// A readout is one its operation's manifest declares, of an operation its tool owns a
/// parameter of, declared once (decision 19).
#[test]
fn a_readout_is_its_operations_and_declared_once() {
    let reading = |operation: &'static str, readouts: &'static [OperationReadout]| {
        let param = if operation == "grain" {
            "strength"
        } else {
            "noise"
        };
        let mut tool = fake("reading", &[Owned::new(operation, param)], Vec::new());
        tool.definition = Box::leak(Box::new(ProcessingDefinition {
            readouts,
            ..*tool.definition
        }));
        let (_, rejected) = accept(&[&tool], OPERATIONS);
        rejected.into_iter().map(|r| r.error).collect::<Vec<_>>()
    };
    const MASK: OperationReadout = OperationReadout {
        id: "mask_histogram",
        operation: "toneequal",
    };
    assert_eq!(reading("toneequal", &[MASK]), []);
    let refused = |readout: &'static str, operation: &'static str| ToolError::ReadoutOperation {
        readout,
        operation,
    };
    let unknown = OperationReadout {
        id: "input_histogram",
        ..MASK
    };
    let unknown: &'static [OperationReadout] = Box::leak(Box::new([unknown]));
    assert_eq!(
        reading("toneequal", unknown),
        [refused("input_histogram", "toneequal")]
    );
    assert_eq!(
        reading("toneequal", &[MASK, MASK]),
        [refused("mask_histogram", "toneequal")]
    );
    // Another operation's, which the tool owns nothing of.
    assert_eq!(
        reading("grain", &[MASK]),
        [refused("mask_histogram", "toneequal")]
    );
}

/// A readout of an operation the tool owns nothing of is one where a tool accepted before
/// it, whose auto adjust and its own exclude each other, declares the same readout
/// (decision 156): Colour Calibration's of White Balance's `chroma_grid`, accepted after
/// White Balance and refused without it.
#[test]
fn a_readout_of_an_excluded_tool_s_operation_is_accepted_after_that_tool() {
    use crate::processing::colour_calibration::ColourCalibration;
    use crate::processing::white_balance::WhiteBalance;
    let (accepted, rejected) = accept(&[&WhiteBalance, &ColourCalibration], OPERATIONS);
    assert_eq!(accepted.len(), 2);
    assert_eq!(rejected, []);
    let (_, rejected) = accept(&[&ColourCalibration], OPERATIONS);
    let errors: Vec<_> = rejected.into_iter().map(|r| r.error).collect();
    assert_eq!(
        errors,
        [ToolError::ReadoutOperation {
            readout: "chroma_grid",
            operation: "temperature",
        }]
    );
}

/// A view is one its operation's manifest lists, of an operation its tool owns a
/// parameter of (decision 107).
#[test]
fn a_view_is_one_its_operation_lists() {
    let showing = |param: &'static str, view: &'static str| {
        let mut tool = fake("showing", &[Owned::new("toneequal", param)], Vec::new());
        let end: &'static [End] = Box::leak(Box::new([End::View(ViewEnd {
            id: view,
            operation: "toneequal",
        })]));
        let rows: &'static [Row] = Box::leak(Box::new([
            Row::Slider(Slider::new("amount")),
            Row::Line {
                start: LineStart::None,
                readouts: &[],
                end,
            },
        ]));
        tool.definition = Box::leak(Box::new(ProcessingDefinition {
            tool: ToolDefinition {
                tabs: Box::leak(Box::new([Tab { id: None, rows }])),
                ..tool.definition.tool
            },
            ..*tool.definition
        }));
        let (_, rejected) = accept(&[&tool], OPERATIONS);
        rejected.into_iter().map(|r| r.error).collect::<Vec<_>>()
    };
    let refused = |view: &'static str| ToolError::ViewOperation {
        view,
        operation: "toneequal",
    };
    assert_eq!(showing("noise", "zones"), []);
    assert_eq!(showing("noise", "outlines"), [refused("outlines")]);
}

#[test]
fn rows_following_a_control_that_is_not_a_choice_or_a_toggle_are_refused() {
    const AMOUNT: &[Row] = &[Row::Slider(Slider::new("amount"))];
    let following = |id: &'static str, control: &'static str| {
        let mut tool = fake(id, &[], Vec::new());
        let rows: &'static [Row] = Box::leak(Box::new([Row::When {
            control,
            is: &["true"],
            rows: AMOUNT,
        }]));
        tool.definition = Box::leak(Box::new(ProcessingDefinition {
            tool: ToolDefinition {
                tabs: Box::leak(Box::new([Tab { id: None, rows }])),
                ..tool.definition.tool
            },
            ..*tool.definition
        }));
        tool
    };
    let (missing, number) = (following("missing", "gone"), following("number", "amount"));
    let (accepted, rejected) = accept(&[&Sample, &missing, &number], OPERATIONS);
    assert_eq!(accepted.len(), 1);
    let errors: Vec<_> = rejected.iter().map(|r| (r.tool, &r.error)).collect();
    assert_eq!(
        errors,
        [
            (
                "missing",
                &ToolError::Definition(DefinitionError::Condition("gone"))
            ),
            (
                "number",
                &ToolError::Definition(DefinitionError::Condition("amount"))
            ),
        ]
    );
}

#[test]
fn a_sweep_finds_follow_writes_that_rewrite_their_control_or_name_none_in_range() {
    use crate::testing::{Follow, Following};
    let image = testing::image();
    assert!(sweep(&Following(Follow::Size), OPERATIONS, &image).is_empty());
    // Once for each of the 18 values grain's sweep tries, 0 to 100.
    for (follow, says) in [
        (
            Follow::OutOfRange,
            "sample, following grain 100: bias is 150, outside 0 to 100",
        ),
        (
            Follow::Unknown,
            "sample, following grain 100: writes contrast, which it lacks",
        ),
        (
            Follow::Itself,
            "sample, following grain 100: rewrites grain",
        ),
    ] {
        let problems = sweep(&Following(follow), OPERATIONS, &image);
        assert_eq!(problems.len(), 18, "{follow:?}: {problems:?}");
        assert_eq!(problems.last().map(String::as_str), Some(says));
    }
}

/// A follow write of the followed choice's own declared fallback is no rewrite (decision
/// 126), as a rewrite of anything else is (above), and a followed control in no row that no
/// follow write sets is a problem.
#[test]
fn a_sweep_takes_a_followed_choice_s_fallback_and_finds_one_never_written() {
    use crate::testing::{Follow, Following};
    use crate::{Followed, Rewrite};
    let image = testing::image();
    assert!(sweep(&Following(Follow::Fallback), OPERATIONS, &image).is_empty());
    // A followed control in no row, which nothing writes.
    static FOLLOWED: [Followed; 1] = [Followed {
        control: "level",
        rewrite: Rewrite::Never,
    }];
    let mut tool = fake("rowless", &[], Vec::new());
    tool.definition = Box::leak(Box::new(ProcessingDefinition {
        controls: Box::leak(Box::new([
            Control::number("amount", (0.0, 1.0), 0.01, 0.0, None),
            Control::number("level", (0.0, 1.0), 0.01, 0.0, None),
        ])),
        adjust: &[],
        followed: &FOLLOWED,
        ..*tool.definition
    }));
    tool.definition.check().unwrap();
    assert_eq!(
        sweep(&tool, OPERATIONS, &image),
        ["rowless: level has no row and no follow write sets it"]
    );
}

/// A control kept with no row is there for what it binds (decision 126): one that binds
/// nothing at any value is found.
#[test]
fn a_sweep_finds_a_kept_control_that_binds_nothing() {
    let image = testing::image();
    let kept = |sets: Vec<Setting>| {
        let mut tool = fake("kept", &[Owned::new("exposure", "exposure")], sets);
        tool.definition = Box::leak(Box::new(ProcessingDefinition {
            controls: Box::leak(Box::new([
                Control::number("amount", (0.0, 1.0), 0.01, 0.0, None),
                Control::number("level", (0.0, 1.0), 0.01, 0.0, None),
            ])),
            kept: &["level"],
            mapping: &[],
            ..*tool.definition
        }));
        tool.definition.check().unwrap();
        sweep(&tool, OPERATIONS, &image)
    };
    let exposure = Setting::new("exposure", "exposure", Value::Float(0.5));
    assert!(kept(vec![exposure]).is_empty());
    assert_eq!(
        kept(Vec::new()),
        ["kept: level is kept with no row and binds nothing"]
    );
}

/// A switched tool that plans itself, as Levels with its kept Preserve, is held to the same
/// rule: whether it binds anything at its defaults does not excuse a kept control that
/// binds nothing at any value.
#[test]
fn a_sweep_finds_a_kept_control_of_a_switched_self_planning_tool_that_binds_nothing() {
    let image = testing::image();
    let mut tool = fake(
        "planning",
        &[Owned::new("exposure", "exposure")],
        Vec::new(),
    );
    tool.definition = Box::leak(Box::new(ProcessingDefinition {
        controls: Box::leak(Box::new([
            Control::number("amount", (0.0, 1.0), 0.01, 0.0, None),
            Control::number("level", (0.0, 1.0), 0.01, 0.0, None),
        ])),
        switched: true,
        kept: &["level"],
        mapping: &[],
        ..*tool.definition
    }));
    tool.definition.check().unwrap();
    tool.plans_itself = true;
    assert!(!tool.planned_while_on());
    assert_eq!(
        sweep(&tool, OPERATIONS, &image),
        ["planning: level is kept with no row and binds nothing"]
    );
}

/// A kept control the tool says acts on nothing at the photo's defaults is not held to
/// binding there, as Lens Correction's Lensfun controls on a photo whose method the
/// tool cannot apply; one it leaves available still is.
#[test]
fn a_sweep_excuses_a_kept_control_unavailable_at_the_defaults() {
    let image = testing::image();
    let kept = |unavailable: &'static [&'static str]| {
        let mut tool = fake("kept", &[Owned::new("exposure", "exposure")], Vec::new());
        tool.unavailable = unavailable;
        tool.definition = Box::leak(Box::new(ProcessingDefinition {
            controls: Box::leak(Box::new([
                Control::number("amount", (0.0, 1.0), 0.01, 0.0, None),
                Control::number("level", (0.0, 1.0), 0.01, 0.0, None),
            ])),
            kept: &["level"],
            mapping: &[],
            ..*tool.definition
        }));
        tool.definition.check().unwrap();
        sweep(&tool, OPERATIONS, &image)
    };
    assert!(kept(&["level"]).is_empty());
    assert_eq!(
        kept(&[]),
        ["kept: level is kept with no row and binds nothing"]
    );
}

/// Sample's coarseness reaches up to 100 % plus the bias (decision 30): a bias of 20 %
/// leaves 150 % outside, which the clamp writes at 120 %, and nothing else.
#[test]
fn a_range_follows_the_tool_s_values_and_the_clamp_brings_a_number_inside() {
    let mut values = Sample.definition().defaults();
    values.set("coarseness", ControlValue::Number(150.0));
    let at = |values: &Controls| range(&Sample, "coarseness", values).unwrap().unwrap();
    assert_eq!((at(&values).max, at(&values).soft), (200.0, (50.0, 200.0)));
    assert!(clamp(&Sample, &values).is_empty());
    values.set("bias", ControlValue::Number(20.0));
    assert_eq!((at(&values).max, at(&values).soft), (120.0, (50.0, 120.0)));
    let writes = clamp(&Sample, &values);
    assert_eq!(
        writes.iter().collect::<Vec<_>>(),
        [("coarseness", &ControlValue::Number(120.0))]
    );
    // A control that is no number has none; one with a static range, the definition's.
    assert_eq!(range(&Sample, "size", &values), None);
    assert_eq!(
        range(&Sample, "grain", &values),
        Some(Ok(Sample.definition().range("grain").unwrap()))
    );
}

/// [`Sample`] with ranges that break a rule, the one its name says, for the sweep to
/// find; its presets and pair are Sample's.
struct Ranged(&'static str);

impl ProcessingTool for Ranged {
    fn definition(&self) -> &'static ProcessingDefinition {
        Sample.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        Sample.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn preset(&self, preset: &str, option: &str, image: &ImageContext) -> Option<Controls> {
        Sample.preset(preset, option, image)
    }

    fn range(&self, control: &str, values: &Controls) -> Option<Range> {
        let range = Sample.range(control, values)?;
        let up_to = |max: f32| Range {
            max,
            soft: (range.min, max),
            ..range
        };
        let (grain, coarseness) = (values.number("grain"), values.number("coarseness"));
        Some(match (self.0, control) {
            // Up to its own value, at least just above its minimum.
            ("its own value", "coarseness") => up_to(coarseness.max(60.0)),
            // Below its default of 100 % while the bias is under 50 %.
            ("its default outside", "coarseness") if values.number("bias") < 50.0 => up_to(90.0),
            // Beyond the definition's 200 %.
            ("beyond the definition's", "coarseness") => up_to(300.0),
            // A track at the defaults other than the definition's.
            ("a track", "coarseness") => Range {
                soft: (50.0, 150.0),
                ..range
            },
            // Coarseness up to 200 % less the grain, and brightness up to 1 EV while
            // coarseness is at most 100 % and the grain over 50 %: every control at its
            // end clamps coarseness from 200 % to 100 %, which then leaves brightness,
            // at 4 EV, outside.
            ("a chain", "coarseness") => up_to(200.0 - grain),
            ("a chain", "brightness") if coarseness <= 100.0 && grain > 50.0 => up_to(1.0),
            // The bias, which the pair covers, from a tenth of the grain.
            ("a view's control", "bias") => Range {
                min: grain / 10.0,
                soft: (grain / 10.0, range.max),
                ..range
            },
            // Coarseness up to 99 % on coarse grain neither off nor at its end, as the
            // grainy look writes it, so that the look needs a clamp; no state the
            // sweep tries has one.
            ("a look", "coarseness")
                if values.choice("size") == 2 && grain > 0.0 && grain < 100.0 =>
            {
                up_to(99.0)
            }
            _ => range,
        })
    }
}

#[test]
fn a_sweep_finds_a_range_that_breaks_a_rule() {
    let image = testing::image();
    assert!(sweep(&Sample, OPERATIONS, &image).is_empty());
    for (fault, says) in [
        ("its own value", "its range moves with its own value"),
        ("its default outside", "its default 100 is outside"),
        (
            "beyond the definition's",
            "does not hold inside the definition's",
        ),
        (
            "a track",
            "at its defaults its track and step are not the definition's",
        ),
        (
            "a chain",
            "sample, every control at its end: one clamp pass is not enough",
        ),
        (
            "a view's control",
            "sample.bias, grain 100: a view covers it and its range moves",
        ),
        ("a look", "sample.look: grainy needs a clamp"),
    ] {
        let problems = sweep(&Ranged(fault), OPERATIONS, &image);
        assert!(
            problems.iter().any(|problem| problem.contains(says)),
            "{fault}: {problems:?}"
        );
    }
}

#[test]
fn a_sweep_finds_a_binding_that_sets_what_it_does_not_own_or_too_much() {
    let image = testing::image();
    let strays = fake(
        "strays",
        &[Owned::new("grain", "strength")],
        vec![Setting::new("exposure", "black", Value::Float(0.0))],
    );
    let too_much = fake(
        "too_much",
        &[Owned::new("grain", "strength")],
        vec![Setting::new("grain", "strength", Value::Float(150.0))],
    );
    let wrong_kind = fake(
        "wrong_kind",
        &[Owned::new("grain", "strength")],
        vec![Setting::new("grain", "strength", Value::Bool(true))],
    );
    for tool in [&strays, &too_much, &wrong_kind] {
        assert!(
            !sweep(tool, OPERATIONS, &image).is_empty(),
            "{}",
            tool.definition.tool.id
        );
    }
    let fine = fake(
        "fine",
        &[Owned::new("grain", "strength")],
        vec![Setting::new("grain", "strength", Value::Float(50.0))],
    );
    assert!(sweep(&fine, OPERATIONS, &image).is_empty());
}

/// [`testing::Mapped`] with its binding losing `strength`, as a hand-written part that
/// disagrees with the table would.
struct Lossy;

impl ProcessingTool for Lossy {
    fn definition(&self) -> &'static ProcessingDefinition {
        testing::Mapped.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        testing::Mapped.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        let mut settings = testing::Mapped.bind(values, image, base);
        settings.retain(|setting| setting.param != "strength");
        settings
    }
}

fn mapped_params(strength: f32, compensate: bool) -> Params {
    let mut grain = ParamValues::new();
    grain.set("strength", Value::Float(strength));
    grain.set("midtones_bias", Value::Float(50.0));
    let mut curve = ParamValues::new();
    curve.set("compensate_middle_grey", Value::Bool(compensate));
    curve.set("curve_type_0", Value::Choice(0));
    let mut params = Params::new();
    params.set("grain", 0, grain);
    params.set("rgbcurve", 1, curve);
    params
}

/// darktable's values come back from a binding that is its table, the parameters the
/// tool does not bind at their defaults; a binding that loses a value fails, and a value
/// `reads` leaves out is not compared (decision 51).
#[test]
fn a_round_trip_gives_back_every_value_the_setup_reads() {
    let image = testing::image();
    let every = |_: &str, _: &str, _: &ParamValues| true;
    let params = mapped_params(40.0, true);
    assert_eq!(
        round_trip(&testing::Mapped, OPERATIONS, &params, &image, &every),
        Vec::<String>::new()
    );
    let lost = round_trip(&Lossy, OPERATIONS, &params, &image, &every);
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert!(lost[0].contains("strength"), "{lost:?}");
    let not_read = |_: &str, param: &str, _: &ParamValues| param != "strength";
    assert!(round_trip(&Lossy, OPERATIONS, &params, &image, &not_read).is_empty());
    // At grain's default the lost value comes back as the default all the same.
    let at_default = mapped_params(25.0, false);
    assert!(round_trip(&Lossy, OPERATIONS, &at_default, &image, &every).is_empty());
}

/// [`testing::LensNames`] with its mapping table `mapping` and its controls `controls`.
fn lens_names(mapping: &'static [Mapping], controls: &'static [Control]) -> ProcessingDefinition {
    ProcessingDefinition {
        mapping,
        controls,
        ..*testing::LensNames.definition()
    }
}

/// A text control maps one text parameter of its most bytes as it is, in one row, so the
/// session finds what its operation lists and where a choice's follow writes go; any
/// other binding is refused (decisions 169 and 171).
#[test]
fn a_text_control_maps_one_text_parameter_of_its_most_bytes_as_it_is() {
    assert_eq!(
        text_bindings(testing::LensNames.definition(), OPERATIONS),
        Ok(())
    );
    let (accepted, rejected) = accept(&[&testing::LensNames], OPERATIONS);
    assert_eq!((accepted.len(), rejected), (1, Vec::new()));
    let controls = testing::LensNames.definition().controls;
    let row = |control, param, map| Mapping {
        control,
        param: Owned::new("lens", param),
        map,
    };
    let camera = row("camera", "camera", Map::Same);
    let lens = row("lens", "lens", Map::Same);
    static SHORTER: [Control; 2] = [
        Control::text_of("camera", "", 126),
        Control::text_of("lens", "", 127),
    ];
    let refused = |mapping: Vec<Mapping>, controls: &'static [Control]| {
        let definition = lens_names(Box::leak(mapping.into()), controls);
        text_bindings(&definition, OPERATIONS)
    };
    let camera_refused = Err(ToolError::TextBinding { control: "camera" });
    for (mapping, controls) in [
        // No row, two rows, a number's parameter, another transfer and other most bytes.
        (vec![lens], controls),
        (vec![camera, camera, lens], controls),
        (vec![row("camera", "crop", Map::Same), lens], controls),
        (
            vec![row("camera", "camera", Map::Factor(1.0)), lens],
            controls,
        ),
        (vec![camera, lens], &SHORTER[..]),
    ] {
        assert_eq!(
            refused(mapping.clone(), controls),
            camera_refused,
            "{mapping:?}"
        );
    }
    assert_eq!(refused(vec![camera, lens], controls), Ok(()));
}

/// [`testing::LensNames`]' definition on a tool owning only grain's strength, so its Scale's
/// compute reads what an operation computes that the tool owns no parameter of.
struct Unowning;

impl ProcessingTool for Unowning {
    fn definition(&self) -> &'static ProcessingDefinition {
        testing::LensNames.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        static OWNS: [Owned; 1] = [Owned::new("grain", "strength")];
        &OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

/// A compute end item reads only what an operation its tool owns a parameter of computes,
/// as a computed row does (decision 87).
#[test]
fn a_compute_reads_what_an_operation_its_tool_drives_computes() {
    let (_, rejected) = accept(&[&Unowning], OPERATIONS);
    assert_eq!(
        rejected,
        [Rejected {
            tool: "lens_names",
            error: ToolError::ComputedOperation {
                computed: "lensfun_autoscale",
                operation: "lens",
            },
        }]
    );
}

/// Lens Correction's definition on a tool owning only grain's strength, so its fields' lists
/// read what an operation computes that the tool owns no parameter of.
struct UnowningLists;

impl ProcessingTool for UnowningLists {
    fn definition(&self) -> &'static ProcessingDefinition {
        crate::processing::lens_correction::LensCorrection.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        static OWNS: [Owned; 1] = [Owned::new("grain", "strength")];
        &OWNS
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

/// A list of a field of a control's is cut to only what an operation its tool owns a
/// parameter of computes, as a computed row and a compute end item read (decision 87): the
/// lists are checked before the compute that Scale's end item reads.
#[test]
fn a_field_s_list_reads_what_an_operation_its_tool_drives_computes() {
    let (_, rejected) = accept(&[&UnowningLists], OPERATIONS);
    assert_eq!(
        rejected,
        [Rejected {
            tool: "lens_correction",
            error: ToolError::ComputedOperation {
                computed: "lensfun_min_focal",
                operation: "lens",
            },
        }]
    );
}

/// An operation that lists two notes, `alpha` and `beta` (decision 171), and does nothing
/// else; [`Lined`] owns its one parameter.
struct Noting;

static NOTING_MANIFEST: Manifest = Manifest {
    id: "noting",
    version: 1,
    slot: Slot {
        stage: Stage::WorkingSpace,
        order: 99.5,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: false,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    provenance: None,
    notes: &["alpha", "beta"],
};

static NOTING_SCHEMA: Schema = Schema {
    version: 1,
    params: &[Param {
        name: "amount",
        kind: Kind::Float {
            default: 0.0,
            min: 0.0,
            max: 1.0,
        },
    }],
};

static NOTING_KERNEL: Kernel = Kernel {
    name: "noting",
    wgsl: "",
    derivatives: false,
};

impl Operation for Noting {
    fn manifest(&self) -> &'static Manifest {
        &NOTING_MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &NOTING_SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &NOTING_KERNEL
    }

    fn defaults(&self, _: &ImageContext) -> ParamValues {
        NOTING_SCHEMA.defaults()
    }

    fn prepare(
        &self,
        _: &ParamValues,
        _: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        Ok(Prepared::per_pixel(input, Vec::new(), Vec::new()))
    }
}

/// A tool owning `noting`'s amount, whose page holds the warning lines `lines` (each its
/// own line), a slider's end warning `end` where given, and which says `noted` are turned
/// on by notes.
struct Lined {
    definition: &'static ProcessingDefinition,
    noted: &'static [&'static str],
}

impl ProcessingTool for Lined {
    fn definition(&self) -> &'static ProcessingDefinition {
        self.definition
    }

    fn owns(&self) -> &'static [Owned] {
        static OWNS: [Owned; 1] = [Owned::new("noting", "amount")];
        &OWNS
    }

    fn noted(&self) -> &'static [&'static str] {
        self.noted
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

fn lined(
    lines: &[&'static str],
    end: Option<&'static str>,
    noted: &'static [&'static str],
) -> Lined {
    let mut rows = vec![Row::Slider(match end {
        Some(id) => Slider::new("amount").end(End::Warning(id)),
        None => Slider::new("amount"),
    })];
    for line in lines {
        rows.push(Row::Line {
            start: LineStart::Warning(Box::leak(vec![*line].into())),
            readouts: &[],
            end: &[],
        });
    }
    let tabs: &'static [Tab] = Box::leak(Box::new([Tab {
        id: None,
        rows: Box::leak(rows.into()),
    }]));
    let base = fake("lined", &[], Vec::new()).definition;
    Lined {
        definition: Box::leak(Box::new(ProcessingDefinition {
            tool: ToolDefinition { tabs, ..base.tool },
            ..*base
        })),
        noted,
    }
}

/// Every note an operation's manifest lists has a warning line of its id in the tool that
/// owns the operation, which the tool says a note turns on, and a warning line the tool
/// says a note turns on is one the manifest lists (decision 171); a line no note turns on,
/// as a pure check's, is free.
#[test]
fn a_note_has_a_warning_line_and_a_line_a_note_turns_on_is_a_note() {
    let operations: [&dyn Operation; 1] = [&Noting];
    let refused = |tool: Lined| accept(&[&tool], &operations).1.into_iter().next();
    let error = |error| {
        Some(Rejected {
            tool: "lined",
            error,
        })
    };
    let missing = |note| {
        error(ToolError::NoteWithoutLine {
            operation: "noting",
            note,
        })
    };
    // A line for each note, one at a time or more, and the tool saying so.
    assert_eq!(
        refused(lined(&["alpha", "beta"], None, &["alpha", "beta"])),
        None
    );
    assert_eq!(
        refused(lined(&["beta", "alpha"], None, &["beta", "alpha"])),
        None
    );
    // A line of the check's own, which no note turns on, beside them.
    assert_eq!(
        refused(lined(&["alpha", "beta", "own"], None, &["alpha", "beta"])),
        None
    );
    // A note with its line that the tool doesn't say a note turns on, so the line would
    // not be said as the note begins.
    assert_eq!(
        refused(lined(&["alpha", "beta"], None, &[])),
        missing("alpha")
    );
    assert_eq!(
        refused(lined(&["alpha", "beta"], None, &["alpha"])),
        missing("beta")
    );
    // A manifest note with no line: none at all, or only the other's.
    assert_eq!(refused(lined(&[], None, &[])), missing("alpha"));
    assert_eq!(
        refused(lined(&["alpha"], None, &["alpha"])),
        missing("beta")
    );
    assert_eq!(refused(lined(&["beta"], None, &[])), missing("alpha"));
    // A warning at a slider's end is no line: the note is shown on a line.
    assert_eq!(
        refused(lined(&["alpha"], Some("beta"), &["alpha"])),
        missing("beta")
    );
    // A line a note turns on that names no note: a typo of one, or one the manifest lacks.
    let unnoted = |line| error(ToolError::LineWithoutNote(line));
    assert_eq!(
        refused(lined(
            &["alpha", "beta", "alphas"],
            None,
            &["alpha", "beta", "alphas"]
        )),
        unnoted("alphas")
    );
    // A note the tool says it turns on that is no line of its page.
    assert_eq!(
        refused(lined(&["alpha", "beta"], None, &["alpha", "beta", "gamma"])),
        unnoted("gamma")
    );
}

/// The built-in tools hold, with the operations: Lens Correction has a warning line of each
/// of the six notes the lens operation lists, which it says its notes turn on.
#[test]
fn lens_correction_has_a_warning_line_for_each_of_the_lens_operation_s_notes() {
    use crate::processing::lens_correction::{LensCorrection, lensfun};
    let lens = OPERATIONS
        .iter()
        .find(|operation| operation.manifest().id == "lens")
        .expect("the lens operation is built in");
    assert_eq!(lens.manifest().notes, lensfun::NOTED);
    let tool: &dyn ProcessingTool = &LensCorrection;
    assert_eq!(tool.noted(), lensfun::NOTED);
    let (accepted, rejected) = accept(&[tool], OPERATIONS);
    assert_eq!((accepted.len(), rejected), (1, Vec::new()));
    // The page's order: the shading line under Corrections, then the five under Lens
    // model.
    assert_eq!(
        tool.definition().warning_lines(),
        [
            "shading_overcorrected",
            "database_unavailable",
            "camera_not_detected",
            "camera_not_found",
            "lens_not_detected",
            "lens_not_found",
        ]
    );
}

/// Raw Black/White Point has a warning line of rawprepare's one note, the white point
/// invalid, which it says the note turns on, under White point.
#[test]
fn raw_black_white_point_has_a_warning_line_for_rawprepare_s_note() {
    use crate::processing::raw_black_white_point::{
        INVALID_WHITE_POINT, RawBlackWhitePoint, WHITE,
    };
    let rawprepare = OPERATIONS
        .iter()
        .find(|operation| operation.manifest().id == "rawprepare")
        .expect("the rawprepare operation is built in");
    assert_eq!(rawprepare.manifest().notes, [INVALID_WHITE_POINT]);
    let tool: &dyn ProcessingTool = &RawBlackWhitePoint;
    assert_eq!(tool.noted(), [INVALID_WHITE_POINT]);
    let (accepted, rejected) = accept(&[tool], OPERATIONS);
    assert_eq!((accepted.len(), rejected), (1, Vec::new()));
    let definition = tool.definition();
    assert_eq!(definition.warning_lines(), [INVALID_WHITE_POINT]);
    let rows: Vec<&Row> = definition.rows().collect();
    let under = rows
        .iter()
        .position(|row| row.controls() == [WHITE])
        .unwrap();
    assert!(matches!(
        rows[under + 1],
        Row::Line {
            start: LineStart::Warning([INVALID_WHITE_POINT]),
            ..
        }
    ));
}
