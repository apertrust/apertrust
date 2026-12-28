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
use apertrust_tools::testing::{self, Defaultless, Pushing, Sample, Stacked};
use apertrust_tools::{Controls, Owned, ProcessingDefinition, Setting};

use super::*;

const TOOLS: &[&dyn ProcessingTool] = &[&Sample];

#[test]
fn defaults_that_panic_during_follow_restore_the_previous_edit() {
    let image = testing::image();
    let before = Edit::default();
    let mut edit = before.clone();
    edit.set_control(
        &Defaultless,
        "amount",
        ControlValue::Number(5.0),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    assert!(matches!(
        edit.follow(
            &before,
            &Defaultless,
            &["amount"],
            &image,
            &Base::new(OPERATIONS, &image)
        ),
        Err(EditError::FollowFailed {
            tool: "defaultless",
            ..
        })
    ));
    assert_eq!(edit, before);
}

/// Each instance's operation and the parameters it sets.
fn planned(edit: &Edit) -> Vec<(&'static str, Vec<(String, Value)>)> {
    instances(edit, OPERATIONS, TOOLS, &testing::image())
        .all()
        .unwrap()
        .into_iter()
        .map(|instance| {
            let params = instance
                .params
                .iter()
                .map(|(name, value)| (name.to_owned(), value.clone()))
                .collect();
            (instance.operation.manifest().id, params)
        })
        .collect()
}

const BASE: [&str; 10] = [
    "rawprepare",
    "temperature",
    "highlights",
    "demosaic",
    "flip",
    "exposure",
    "colorin",
    "channelmixerrgb",
    "agx",
    "colorout",
];

#[test]
fn an_empty_edit_gives_exactly_the_default_pipeline() {
    let planned = planned(&Edit::default());
    let ids: Vec<_> = planned.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, BASE);
    assert!(planned.iter().all(|(_, params)| params.is_empty()));
}

#[test]
fn a_tool_at_its_defaults_adds_nothing() {
    let mut edit = Edit::default();
    edit.set_control(
        &Sample,
        "brightness",
        ControlValue::Number(0.0),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    edit.set_control(
        &Sample,
        "size",
        ControlValue::Choice(2),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    edit.keep(&Sample, "grain", true).unwrap();
    assert!(!edit.is_empty());
    assert_eq!(planned(&edit), planned(&Edit::default()));
}

#[test]
fn tool_values_become_the_parameters_their_binding_derives() {
    let mut edit = Edit::default();
    edit.set_control(
        &Sample,
        "brightness",
        ControlValue::Number(0.5),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    edit.set_control(
        &Sample,
        "grain",
        ControlValue::Number(40.0),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    edit.set_control(
        &Sample,
        "size",
        ControlValue::Choice(2),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    edit.set_param(
        OPERATIONS,
        TOOLS,
        ("exposure", 0),
        "black",
        Value::Float(0.01),
    )
    .unwrap();
    let planned = planned(&edit);
    let ids: Vec<_> = planned.iter().map(|(id, _)| *id).collect();
    // Grain joins at its place, before colorout.
    assert_eq!(ids[..9], BASE[..9]);
    assert_eq!(ids[9..], ["grain", "colorout"]);
    let params = |id| &planned.iter().find(|(i, _)| *i == id).unwrap().1;
    // Brightness is relative to the photo's default exposure, +0.7 EV.
    assert_eq!(
        params("exposure"),
        &[
            ("black".to_owned(), Value::Float(0.01)),
            ("exposure".to_owned(), Value::Float(0.7 + 0.5))
        ]
    );
    let scale = Base::new(OPERATIONS, &testing::image()).float("grain", "scale");
    assert_eq!(
        params("grain"),
        &[
            ("scale".to_owned(), Value::Float(2.0 * scale)),
            ("strength".to_owned(), Value::Float(40.0))
        ]
    );

    // Back to the defaults, the pipeline is the default one again.
    edit.reset_control(&Sample, "grain").unwrap();
    assert!(!planned_ids(&edit).contains(&"grain"));
    edit.reset_tool(&Sample);
    edit.reset_param(OPERATIONS, TOOLS, "exposure", "black")
        .unwrap();
    assert!(edit.is_empty());
    assert_eq!(edit, Edit::default());
}

fn planned_ids(edit: &Edit) -> Vec<&'static str> {
    planned(edit).into_iter().map(|(id, _)| id).collect()
}

#[test]
fn values_out_of_range_of_another_kind_or_unknown_are_refused() {
    let mut edit = Edit::default();
    let refused = |result: Result<(), EditError>| result.unwrap_err();
    assert!(matches!(
        refused(edit.set_control(
            &Sample,
            "brightness",
            ControlValue::Number(4.5),
            &testing::image(),
            &Base::new(OPERATIONS, &testing::image())
        )),
        EditError::Control {
            source: ControlError::OutOfRange { .. },
            ..
        }
    ));
    assert!(matches!(
        refused(edit.set_control(
            &Sample,
            "size",
            ControlValue::Number(1.0),
            &testing::image(),
            &Base::new(OPERATIONS, &testing::image())
        )),
        EditError::Control {
            source: ControlError::WrongKind { .. },
            ..
        }
    ));
    assert!(matches!(
        refused(edit.set_control(
            &Sample,
            "contrast",
            ControlValue::Number(1.0),
            &testing::image(),
            &Base::new(OPERATIONS, &testing::image())
        )),
        EditError::UnknownControl { .. }
    ));
    assert!(matches!(
        tool(TOOLS, "exposure").map(|_| ()),
        Err(EditError::UnknownTool(_))
    ));
    assert!(edit.is_empty());
}

#[test]
fn only_unowned_parameters_of_base_operations_are_set_at_operation_level() {
    let mut edit = Edit::default();
    let mut set =
        |operation, param, value| edit.set_param(OPERATIONS, TOOLS, operation, param, value);
    assert_eq!(
        set(("exposure", 0), "exposure", Value::Float(1.0)),
        Err(EditError::Owned {
            operation: "exposure",
            param: "exposure",
            tool: "sample"
        })
    );
    assert_eq!(
        set(("vignette", 0), "unbound", Value::Bool(false)),
        Err(EditError::Optional {
            operation: "vignette"
        })
    );
    assert!(matches!(
        set(("exposure", 0), "black", Value::Float(2.0)),
        Err(EditError::Param { .. })
    ));
    assert!(matches!(
        set(("no_such_operation", 0), "distortion", Value::Float(0.0)),
        Err(EditError::UnknownOperation(_))
    ));
    assert_eq!(set(("exposure", 0), "black", Value::Float(0.02)), Ok(()));
    // An operation an unedited photo runs has one instance, 0: no tool binds another
    // (decision 140).
    assert_eq!(
        set(("exposure", 1), "black", Value::Float(0.03)),
        Err(EditError::Instance {
            operation: "exposure",
            instance: 1
        })
    );
    assert_eq!(
        edit.params("exposure").unwrap().get("black"),
        Some(Value::Float(0.02))
    );
    // A parameter its tool fixes, with no control, is refused as such; one of its
    // controls' as one it sets.
    let tools = apertrust_tools::TOOLS;
    assert_eq!(
        edit.set_param(OPERATIONS, tools, ("rawprepare", 0), "left", Value::Int(4)),
        Err(EditError::Fixed {
            operation: "rawprepare",
            param: "left",
            tool: "raw_black_white_point"
        })
    );
    assert_eq!(
        EditError::Fixed {
            operation: "rawprepare",
            param: "left",
            tool: "raw_black_white_point"
        }
        .to_string(),
        "rawprepare.left is fixed by the tool raw_black_white_point"
    );
    assert_eq!(
        edit.set_param(
            OPERATIONS,
            tools,
            ("rawprepare", 0),
            "raw_white_point",
            Value::Int(16000)
        ),
        Err(EditError::Owned {
            operation: "rawprepare",
            param: "raw_white_point",
            tool: "raw_black_white_point"
        })
    );
    assert!(matches!(
        edit.set_param(
            OPERATIONS,
            tools,
            ("channelmixerrgb", 0),
            "version",
            Value::Choice(2)
        ),
        Err(EditError::Fixed { .. })
    ));
    // Without tools nothing is owned.
    assert_eq!(
        edit.set_param(
            OPERATIONS,
            &[],
            ("exposure", 0),
            "exposure",
            Value::Float(1.0)
        ),
        Ok(())
    );
}

#[test]
fn a_misbehaving_binding_leaves_out_only_its_own_tool() {
    use apertrust_tools::testing::Faulty;
    let tools: &[&dyn ProcessingTool] = &[&Faulty, &Sample];
    let mut edit = Edit::default();
    edit.set_control(
        &Sample,
        "brightness",
        ControlValue::Number(0.5),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    let derived = |edit: &Edit| {
        let bound = instances(edit, OPERATIONS, tools, &testing::image());
        let exposure = bound
            .instances
            .iter()
            .find(|i| i.operation.manifest().id == "exposure")
            .unwrap()
            .params
            .clone();
        (exposure, bound.failed)
    };
    for (control, error) in [
        (
            "stray",
            ToolError::NotOwned {
                operation: "exposure",
                param: "black",
            },
        ),
        (
            "panic",
            ToolError::Panicked(
                "exposure.no_such_parameter: expected a number, got None".to_owned(),
            ),
        ),
    ] {
        let mut edit = edit.clone();
        edit.set_control(
            &Faulty,
            control,
            ControlValue::Bool(true),
            &testing::image(),
            &Base::new(OPERATIONS, &testing::image()),
        )
        .unwrap();
        let (exposure, failed) = derived(&edit);
        assert_eq!(failed, [("faulty", error)]);
        // Sample's brightness still renders, and nothing of the faulty tool does.
        assert_eq!(exposure.get("exposure"), Some(Value::Float(0.7 + 0.5)));
        assert_eq!(exposure.get("black"), None);
        assert!(
            instances(&edit, OPERATIONS, tools, &testing::image())
                .all()
                .is_err()
        );
    }
    assert!(derived(&edit).1.is_empty());
}

#[test]
fn keeping_marks_a_control_and_releasing_leaves_its_value() {
    let mut edit = Edit::default();
    edit.keep(&Sample, "grain", true).unwrap();
    let values = &edit.tools["sample"];
    assert_eq!(
        (values.get("grain"), values.mark("grain")),
        (None, Some(Mark::Kept))
    );
    edit.keep(&Sample, "grain", false).unwrap();
    assert!(edit.is_empty());
    edit.set_control(
        &Sample,
        "grain",
        ControlValue::Number(10.0),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    edit.keep(&Sample, "grain", false).unwrap();
    let values = &edit.tools["sample"];
    assert_eq!(
        (values.number("grain"), values.mark("grain")),
        (Some(10.0), None)
    );
}

/// [`Sample`] with a look its tool gets wrong, as a bug may: `grainy` gives a
/// brightness in range, then a grain past its own; `untouched` writes `method`, which the
/// row does not name; and `camera` writes nothing.
struct Wrong;

impl ProcessingTool for Wrong {
    fn definition(&self) -> &'static ProcessingDefinition {
        Sample.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        Sample.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn preset(&self, _: &str, option: &str, _: &ImageContext) -> Option<Controls> {
        let grainy = option == "grainy";
        let mut values = Controls::new();
        if option == "camera" {
            return Some(values);
        }
        if option == "untouched" {
            values.set("method", ControlValue::Choice(0));
        }
        values.set("brightness", ControlValue::Number(0.5));
        values.set(
            "grain",
            ControlValue::Number(if grainy { 150.0 } else { 0.0 }),
        );
        if grainy {
            values.set("size", ControlValue::Choice(2));
        }
        Some(values)
    }
}

#[test]
fn an_option_its_tool_gets_wrong_changes_nothing_and_is_the_tool_s_fault() {
    let image = testing::image();
    let mut edit = Edit::default();
    edit.set_control(
        &Wrong,
        "brightness",
        ControlValue::Number(1.0),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    edit.keep(&Wrong, "grain", true).unwrap();
    let before = edit.clone();
    for (option, says) in [
        (
            "grainy",
            "sample.look: grainy failed: grain is 150, outside 0 to 100",
        ),
        (
            "untouched",
            "sample.look: untouched failed: it writes method, which the row does not",
        ),
        ("camera", "sample.look: camera failed: it writes nothing"),
    ] {
        let error = edit
            .apply_preset(
                &Wrong,
                "look",
                option,
                &image,
                &Base::new(OPERATIONS, &image),
            )
            .unwrap_err();
        let EditError::PresetFailed {
            tool,
            preset,
            option: named,
            ..
        } = &error
        else {
            panic!("{error:?}");
        };
        assert_eq!((*tool, *preset, named.as_str()), ("sample", "look", option));
        assert_eq!(error.to_string(), says);
        // Not even the brightness that held: all or nothing.
        assert_eq!(edit, before, "{option}");
    }
}

/// An option a row lacks is unknown where the row lists none of the photo's, and not
/// listed where it does (decision 27), Sample's look listing per photo and Following's
/// not.
#[test]
fn an_option_the_row_lacks_is_unknown_or_not_listed_by_whether_the_row_lists() {
    use apertrust_tools::testing::{Follow, Following};
    let image = testing::image();
    let mut edit = Edit::default();
    let lacks = edit.apply_preset(
        &Following(Follow::Look),
        "look",
        "film",
        &image,
        &Base::new(OPERATIONS, &image),
    );
    assert!(
        matches!(&lacks, Err(EditError::UnknownOption { option, .. }) if option == "film"),
        "{lacks:?}"
    );
    let lacks = edit.apply_preset(
        &Sample,
        "look",
        "film",
        &image,
        &Base::new(OPERATIONS, &image),
    );
    assert!(
        matches!(&lacks, Err(EditError::NotListed { option, .. }) if option == "film"),
        "{lacks:?}"
    );
    assert!(edit.is_empty());
}

/// [`Sample`] with a pair whose inverse overflows, as a bug may make it: grain comes
/// back infinite, bias as Sample gives it.
struct Overflowing;

impl ProcessingTool for Overflowing {
    fn definition(&self) -> &'static ProcessingDefinition {
        Sample.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        Sample.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn view(&self, view: &str, values: &Controls, image: &ImageContext) -> Option<Vec<f32>> {
        Sample.view(view, values, image)
    }

    fn unview(&self, view: &str, coordinates: &[f32], image: &ImageContext) -> Option<Controls> {
        let mut values = Sample.unview(view, coordinates, image)?;
        values.set("grain", ControlValue::Number(f32::INFINITY));
        Some(values)
    }
}

/// `control` set to `value` with its follow writes, as the session sets one: the controls
/// they set to their fallback.
fn set_following(
    edit: &mut Edit,
    tool: &dyn ProcessingTool,
    control: &str,
    value: ControlValue,
) -> Result<FellBack, EditError> {
    let before = edit.clone();
    edit.set_control(
        tool,
        control,
        value,
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )?;
    edit.follow(
        &before,
        tool,
        written(tool, control),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
}

#[test]
fn a_change_s_follow_writes_are_written_with_it_each_kept() {
    use apertrust_tools::testing::{Follow, Following};
    let tool = &Following(Follow::Size);
    let mut edit = Edit::default();
    set_following(&mut edit, tool, "grain", ControlValue::Number(60.0)).unwrap();
    let values = &edit.tools["sample"];
    assert_eq!(
        (values.choice("size"), values.mark("size")),
        (Some(2), Some(Mark::Kept))
    );
    // Released, then a grain that writes the size it holds: nothing changes, so the
    // size stays released.
    edit.keep(tool, "size", false).unwrap();
    set_following(&mut edit, tool, "grain", ControlValue::Number(70.0)).unwrap();
    assert_eq!(edit.tools["sample"].mark("size"), None);
    // A grain set to the value it holds moves nothing, so writes nothing.
    edit.set_control(
        tool,
        "size",
        ControlValue::Choice(1),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    set_following(&mut edit, tool, "grain", ControlValue::Number(70.0)).unwrap();
    assert_eq!(edit.tools["sample"].choice("size"), Some(1));
    // A reset is a change to the default, with its follow writes: a fine grain.
    let before = edit.clone();
    edit.reset_control(tool, "grain").unwrap();
    edit.follow(
        &before,
        tool,
        written(tool, "grain"),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    let values = &edit.tools["sample"];
    assert_eq!(
        (values.get("grain"), values.choice("size")),
        (None, Some(0))
    );
    // What a command writes: a control, or the controls of the view of a coordinate.
    assert_eq!(written(tool, "grain"), ["grain"]);
    assert_eq!(written(tool, "sum"), ["grain", "bias"]);
    assert!(written(tool, "contrast").is_empty());
}

#[test]
fn a_follow_write_its_tool_gets_wrong_is_refused_and_changes_nothing() {
    use apertrust_tools::testing::{Follow, Following};
    for (follow, says) in [
        (Follow::OutOfRange, "bias is 150, outside 0 to 100"),
        (Follow::Unknown, "writes contrast, which it lacks"),
        (Follow::Itself, "rewrites grain, which the change set"),
        (Follow::Panics, "no follow writes for grain"),
    ] {
        let tool = &Following(follow);
        let mut edit = Edit::default();
        edit.set_control(
            tool,
            "brightness",
            ControlValue::Number(1.0),
            &testing::image(),
            &Base::new(OPERATIONS, &testing::image()),
        )
        .unwrap();
        let before = edit.clone();
        let error =
            set_following(&mut edit, tool, "grain", ControlValue::Number(60.0)).unwrap_err();
        assert!(
            matches!(
                &error,
                EditError::FollowFailed {
                    tool: "sample",
                    control: "grain",
                    message,
                } if message == says
            ),
            "{follow:?}: {error:?}"
        );
        // Not even the grain the command set: all or nothing.
        assert_eq!(edit, before, "{follow:?}");
    }
}

/// Several controls set together keep their own values against a follow write
/// (`Edit::follow_together`), where one control set alone refuses it.
#[test]
fn a_follow_write_to_a_control_set_together_is_left_out() {
    use apertrust_tools::testing::{Follow, Following};
    let tool = &Following(Follow::Itself);
    let image = testing::image();
    let mut edit = Edit::default();
    let before = edit.clone();
    let values = [("grain".to_owned(), ControlValue::Number(60.0))];
    edit.set_controls(tool, &values, &image, &Base::new(OPERATIONS, &image))
        .unwrap();
    edit.follow_together(
        &before,
        tool,
        &["grain"],
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let values = &edit.tools["sample"];
    assert_eq!(
        (values.get("grain"), values.mark("grain")),
        (Some(&ControlValue::Number(60.0)), Some(Mark::Kept))
    );
}

/// A follow write may set a followed choice back to its declared fallback while following
/// that choice itself, one change, kept (decision 126): darktable's failed automatic crop
/// choosing its own crop mode off, which the follow says it fell back to, its notice; once
/// at the fallback, a write of it again says nothing. The same tool's write of another
/// value is refused.
#[test]
fn a_follow_write_of_the_followed_choice_s_fallback_is_written() {
    use apertrust_tools::testing::{Follow, Following};
    let tool = &Following(Follow::Fallback);
    let mut edit = Edit::default();
    let fell = set_following(&mut edit, tool, "size", ControlValue::Choice(2)).unwrap();
    assert_eq!(fell, ["size"]);
    let values = &edit.tools["sample"];
    assert_eq!(
        (values.choice("size"), values.mark("size")),
        (Some(0), Some(Mark::Kept))
    );
    let fell = set_following(&mut edit, tool, "grain", ControlValue::Number(60.0)).unwrap();
    assert!(fell.is_empty(), "{fell:?}");
    // Without the declaration the same write rewrites the control the change set.
    let mut edit = Edit::default();
    let error = set_following(&mut edit, &Undeclared, "size", ControlValue::Choice(2)).unwrap_err();
    assert!(
        matches!(
            &error,
            EditError::FollowFailed { control: "size", message, .. }
                if message == "rewrites size, which the change set"
        ),
        "{error:?}"
    );
    assert!(edit.is_empty());
}

/// Sample with [`testing::Follow::Fallback`]'s follow writes but no `followed` declared.
struct Undeclared;

impl ProcessingTool for Undeclared {
    fn definition(&self) -> &'static ProcessingDefinition {
        Sample.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        Sample.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn follow(&self, control: &str, values: &Controls, image: &ImageContext) -> Controls {
        testing::Following(testing::Follow::Fallback).follow(control, values, image)
    }
}

/// `control` set to `value` as the session sets one, its range's moves clamped after.
fn set_clamping(
    edit: &mut Edit,
    tool: &dyn ProcessingTool,
    control: &str,
    value: f32,
) -> Result<(), EditError> {
    let before = edit.clone();
    set_following(edit, tool, control, ControlValue::Number(value))?;
    edit.clamp(
        &before,
        &[tool],
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
}

/// Sample's coarseness reaches up to 100 % plus the bias (decision 30): a value outside
/// the range the tool's values give now is refused; a bias that leaves it outside
/// clamps it in the same change, kept, and one that clamps it to its default resets it.
#[test]
fn a_number_outside_its_moved_range_is_refused_and_one_a_change_leaves_outside_clamped() {
    let mut edit = Edit::default();
    let coarseness = |edit: &Edit| {
        let values = &edit.tools["sample"];
        (values.number("coarseness"), values.mark("coarseness"))
    };
    set_clamping(&mut edit, &Sample, "coarseness", 150.0).unwrap();
    edit.keep(&Sample, "coarseness", false).unwrap();
    set_clamping(&mut edit, &Sample, "bias", 20.0).unwrap();
    assert_eq!(coarseness(&edit), (Some(120.0), Some(Mark::Kept)));
    // Inside the definition's 50 to 200 %, outside the range a bias of 20 % gives.
    let refused = set_clamping(&mut edit, &Sample, "coarseness", 150.0).unwrap_err();
    assert_eq!(
        refused,
        EditError::Control {
            tool: "sample",
            source: ControlError::OutOfRange {
                control: "coarseness",
                value: 150.0,
                min: 50.0,
                max: 120.0
            }
        }
    );
    assert_eq!(coarseness(&edit), (Some(120.0), Some(Mark::Kept)));
    // A bias back up leaves it where the clamp put it.
    set_clamping(&mut edit, &Sample, "bias", 100.0).unwrap();
    assert_eq!(coarseness(&edit).0, Some(120.0));
    // Clamped to its default, 100 %, by a bias of 0: reset, value and mark.
    set_clamping(&mut edit, &Sample, "bias", 0.0).unwrap();
    assert_eq!(coarseness(&edit), (None, None));
}

#[test]
fn a_clamp_of_a_value_the_change_wrote_is_the_tool_s_failure_and_changes_nothing() {
    let mut edit = Edit::default();
    set_clamping(&mut edit, &Pushing, "grain", 10.0).unwrap();
    let before = edit.clone();
    let error = set_clamping(&mut edit, &Pushing, "bias", 20.0).unwrap_err();
    assert_eq!(
        error,
        EditError::ClampFailed {
            tool: "sample",
            control: "coarseness"
        }
    );
    assert_eq!(edit, before);
    // A bias whose range holds the coarseness it writes is a change like any other.
    set_clamping(&mut edit, &Pushing, "bias", 95.0).unwrap();
    assert_eq!(edit.tools["sample"].number("coarseness"), Some(190.0));
}

/// A saved edit holding a number outside the range its tool's values give, as only a
/// hand-written file does, is clamped as it is read, its mark as it was, with a warning.
#[test]
fn a_saved_number_outside_its_moved_range_is_clamped_as_it_is_read() {
    let image = testing::image();
    let mut edit = Edit::default();
    // Set in an order no change can reach: the bias's clamp skipped.
    edit.set_control(
        &Sample,
        "coarseness",
        ControlValue::Number(150.0),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    edit.keep(&Sample, "coarseness", false).unwrap();
    edit.set_control(
        &Sample,
        "bias",
        ControlValue::Number(20.0),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let warnings = edit.clamp_read(TOOLS, &image, &Base::new(OPERATIONS, &image));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with("sample.coarseness is 150"),
        "{warnings:?}"
    );
    let values = &edit.tools["sample"];
    assert_eq!(
        (values.number("coarseness"), values.mark("coarseness")),
        (Some(120.0), None)
    );
    assert!(
        edit.clamp_read(TOOLS, &image, &Base::new(OPERATIONS, &image))
            .is_empty()
    );
}

/// A tool whose defaults for the photo panic is passed over where every tool's
/// ranges are asked, never the change or the photo (decision 30): its own number is
/// held to its definition's range, another tool's change clamps as it would without
/// it, and so does a saved edit as it is read, the faulty tool's value as it was.
#[test]
fn a_tool_whose_defaults_panic_leaves_the_others_ranges_to_hold() {
    let image = testing::image();
    let tools: &[&dyn ProcessingTool] = &[&Defaultless, &Sample];
    let number = ControlValue::Number;
    let mut edit = Edit::default();
    edit.set_control(
        &Defaultless,
        "amount",
        number(5.0),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let outside = edit.set_control(
        &Defaultless,
        "amount",
        number(50.0),
        &image,
        &Base::new(OPERATIONS, &image),
    );
    assert!(
        matches!(
            outside,
            Err(EditError::Control {
                tool: "defaultless",
                source: ControlError::OutOfRange { .. }
            })
        ),
        "{outside:?}"
    );
    edit.set_control(
        &Sample,
        "coarseness",
        number(150.0),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let before = edit.clone();
    edit.set_control(
        &Sample,
        "bias",
        number(20.0),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    edit.clamp(&before, tools, &image, &Base::new(OPERATIONS, &image))
        .unwrap();
    assert_eq!(edit.tools["sample"].number("coarseness"), Some(120.0));

    // Saved in an order no change can reach, as a hand-written file may hold it.
    let mut saved = before;
    saved
        .set_control(
            &Sample,
            "bias",
            number(20.0),
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
    let warnings = saved.clamp_read(tools, &image, &Base::new(OPERATIONS, &image));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(saved.tools["sample"].number("coarseness"), Some(120.0));
    assert_eq!(saved.tools["defaultless"].number("amount"), Some(5.0));
}

#[test]
fn an_infinite_value_from_a_view_s_inverse_is_the_tool_s_fault_and_changes_nothing() {
    let image = testing::image();
    let mut edit = Edit::default();
    edit.set_control(
        &Overflowing,
        "brightness",
        ControlValue::Number(1.0),
        &testing::image(),
        &Base::new(OPERATIONS, &testing::image()),
    )
    .unwrap();
    let before = edit.clone();
    let mut held = Held::default();
    let error = edit
        .set_coordinate(
            &mut held,
            &Overflowing,
            "difference",
            ControlValue::Number(-40.0),
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap_err();
    assert!(
        matches!(
            &error,
            EditError::ViewFailed {
                tool: "sample",
                view: "pair",
                message,
            } if message == "no finite number for grain"
        ),
        "{error:?}"
    );
    assert_eq!(edit, before);
    assert!(held.0.is_empty());
}

/// Sample, but its size lists coarse only on a photo that records an exposure bias, as
/// a tool's lists may follow the photo (decision 30), and its size's list panicking
/// or out of order where `Fault` says. So the look's grainy, and its grain above 50 %
/// through Following's size, write coarse, which a photo may not list. Each test's
/// thread counts the times it is asked for a list.
struct Narrow(Fault);

thread_local! {
    static NARROW_ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    Panics,
    Unordered,
}

impl ProcessingTool for Narrow {
    fn definition(&self) -> &'static ProcessingDefinition {
        Sample.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        Sample.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn options(&self, control: &str, image: &ImageContext) -> Vec<&'static str> {
        NARROW_ASKED.with(|asked| asked.set(asked.get() + 1));
        let bias = image.camera.as_ref().map_or(0.0, |c| c.exposure_bias);
        match (control, self.0) {
            ("size", Fault::Panics) => panic!("no list for size"),
            ("size", Fault::Unordered) => vec!["medium", "fine"],
            ("size", Fault::None) if bias == 0.0 => vec!["fine", "medium"],
            _ => Sample.options(control, image),
        }
    }

    fn preset(&self, preset: &str, option: &str, image: &ImageContext) -> Option<Controls> {
        Sample.preset(preset, option, image)
    }

    fn follow(&self, control: &str, values: &Controls, image: &ImageContext) -> Controls {
        testing::Following(testing::Follow::Size).follow(control, values, image)
    }
}

/// The photo `testing::image` gives, recording this exposure bias.
fn biased(bias: f32) -> ImageContext {
    let mut image = testing::image();
    if let Some(camera) = &mut image.camera {
        camera.exposure_bias = bias;
    }
    image
}

#[test]
fn an_option_the_photo_does_not_list_is_refused_and_one_it_lists_set() {
    let (plain, image) = (testing::image(), biased(-0.7));
    let mut edit = Edit::default();
    let camera = ControlValue::Choice(3);
    assert_eq!(
        edit.set_control(
            &Sample,
            "method",
            camera.clone(),
            &plain,
            &Base::new(OPERATIONS, &plain)
        ),
        Err(EditError::NotListed {
            tool: "sample",
            control: "method",
            option: "camera".to_owned(),
        })
    );
    assert!(edit.is_empty());
    edit.set_control(
        &Sample,
        "method",
        camera.clone(),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    assert_eq!(edit.tool("sample").unwrap().get("method"), Some(&camera));
    edit.reset_control(&Sample, "method").unwrap();
    assert!(edit.is_empty());
    // A number reads no list; a choice reads its own.
    let grain = Sample.definition().control("grain").unwrap();
    assert_eq!(
        listed(&Sample, grain, &plain, &Base::new(OPERATIONS, &plain)),
        (Vec::new(), None)
    );
    let asked = || NARROW_ASKED.with(std::cell::Cell::get);
    let before = asked();
    let narrow = Narrow(Fault::None);
    edit.set_control(
        &narrow,
        "grain",
        ControlValue::Number(10.0),
        &plain,
        &Base::new(OPERATIONS, &plain),
    )
    .unwrap();
    assert_eq!(asked(), before);
    edit.set_control(
        &narrow,
        "size",
        ControlValue::Choice(0),
        &plain,
        &Base::new(OPERATIONS, &plain),
    )
    .unwrap();
    assert_eq!(asked(), before + 1);
}

#[test]
fn a_preset_or_a_follow_write_of_an_option_the_photo_does_not_list_is_the_tool_s_failure() {
    let plain = testing::image();
    let tool = Narrow(Fault::None);
    let mut edit = Edit::default();
    let error = edit
        .apply_preset(
            &tool,
            "look",
            "grainy",
            &plain,
            &Base::new(OPERATIONS, &plain),
        )
        .unwrap_err();
    assert!(
        matches!(
            &error,
            EditError::PresetFailed { option, message, .. }
                if option == "grainy" && message == "size coarse, which this photo does not list"
        ),
        "{error:?}"
    );
    assert!(edit.is_empty());
    // On a photo that lists coarse, grainy applies.
    edit.apply_preset(
        &tool,
        "look",
        "grainy",
        &biased(-0.7),
        &Base::new(OPERATIONS, &biased(-0.7)),
    )
    .unwrap();
    // Grain above 50 % writes size coarse, which this photo does not list.
    let mut edit = Edit::default();
    let before = edit.clone();
    edit.set_control(
        &tool,
        "grain",
        ControlValue::Number(60.0),
        &plain,
        &Base::new(OPERATIONS, &plain),
    )
    .unwrap();
    let error = edit
        .follow(
            &before,
            &tool,
            &["grain"],
            &plain,
            &Base::new(OPERATIONS, &plain),
        )
        .unwrap_err();
    assert!(
        matches!(
            &error,
            EditError::FollowFailed { control: "grain", message, .. }
                if message == "writes size coarse, which this photo does not list"
        ),
        "{error:?}"
    );
    assert_eq!(edit, before);
    // A write of the option the size holds already, from another photo's edit, changes
    // nothing and fails nothing.
    let mut edit = Edit::default();
    edit.set_control(
        &tool,
        "size",
        ControlValue::Choice(2),
        &biased(-0.7),
        &Base::new(OPERATIONS, &biased(-0.7)),
    )
    .unwrap();
    let before = edit.clone();
    edit.set_control(
        &tool,
        "grain",
        ControlValue::Number(60.0),
        &plain,
        &Base::new(OPERATIONS, &plain),
    )
    .unwrap();
    edit.follow(
        &before,
        &tool,
        &["grain"],
        &plain,
        &Base::new(OPERATIONS, &plain),
    )
    .unwrap();
    let size = edit.tool("sample").unwrap().get("size");
    assert_eq!(size, Some(&ControlValue::Choice(2)));
}

#[test]
fn a_list_that_panics_or_does_not_hold_together_lists_every_option() {
    let plain = testing::image();
    let size = Sample.definition().control("size").unwrap();
    let narrow = listed(
        &Narrow(Fault::None),
        size,
        &plain,
        &Base::new(OPERATIONS, &plain),
    );
    assert_eq!(narrow, (vec!["fine", "medium"], None));
    for (fault, says) in [
        (Fault::Panics, "no list for size"),
        (
            Fault::Unordered,
            "size lists an option twice or out of order",
        ),
    ] {
        let (listed, failed) = listed(&Narrow(fault), size, &plain, &Base::new(OPERATIONS, &plain));
        assert_eq!(listed, ["fine", "medium", "coarse"]);
        assert_eq!(failed.as_deref(), Some(says));
        // So every option is taken.
        let mut edit = Edit::default();
        edit.set_control(
            &Narrow(fault),
            "size",
            ControlValue::Choice(2),
            &plain,
            &Base::new(OPERATIONS, &plain),
        )
        .unwrap();
    }
}

/// Each instance's operation planned for `edit` with Grain, a switched tool, alone.
fn planned_with_grain(edit: &Edit) -> Vec<(&'static str, Vec<(String, Value)>)> {
    let tools: &[&dyn ProcessingTool] = &[&apertrust_tools::processing::grain::Grain];
    instances(edit, OPERATIONS, tools, &testing::image())
        .all()
        .unwrap()
        .into_iter()
        .map(|instance| {
            let params = instance
                .params
                .iter()
                .map(|(name, value)| (name.to_owned(), value.clone()))
                .collect();
            (instance.operation.manifest().id, params)
        })
        .collect()
}

/// A switched tool (decision 32): off until a control is written, whatever the
/// value, and then on, its operation planned at its own defaults for every control not
/// set; a control reset or kept leaves it on, and its reset turns it off.
#[test]
fn a_switched_tool_is_on_from_a_control_s_write_until_its_reset() {
    use apertrust_tools::processing::grain::Grain;
    let image = testing::image();
    let none = planned_with_grain(&Edit::default());
    let grain = |edit: &Edit| {
        planned_with_grain(edit)
            .into_iter()
            .find(|(id, _)| *id == "grain")
            .map(|(_, params)| params)
    };
    let mut edit = Edit::default();
    assert!(!edit.is_on(&Grain));
    // Keeping a control never turns it on.
    edit.keep(&Grain, "coarseness", true).unwrap();
    assert!(!edit.is_on(&Grain));
    assert_eq!(planned_with_grain(&edit), none);
    // A write at the default turns it on, grain at the operation's defaults.
    edit.set_control(
        &Grain,
        "strength",
        ControlValue::Number(25.0),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    assert!(edit.is_on(&Grain));
    assert_eq!(grain(&edit), Some(Vec::new()));
    // A move binds only the control moved.
    edit.set_control(
        &Grain,
        "strength",
        ControlValue::Number(40.0),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let strength = vec![("strength".to_owned(), Value::Float(40.0))];
    assert_eq!(grain(&edit), Some(strength));
    // Its reset, and every keep released, leave it on at darktable's defaults.
    edit.reset_control(&Grain, "strength").unwrap();
    edit.keep(&Grain, "coarseness", false).unwrap();
    assert!(edit.is_on(&Grain));
    assert!(!edit.is_empty());
    assert_eq!(grain(&edit), Some(Vec::new()));
    // The tool's reset turns it off, as no edit.
    edit.reset_tool(&Grain);
    assert!(!edit.is_on(&Grain));
    assert_eq!(edit, Edit::default());
    assert_eq!(planned_with_grain(&edit), none);
}

/// A tool on by default (decision 115) is on untouched, and a write leaves no on state
/// in its values. Turned off, it keeps its values, is no longer empty, and leaves out
/// each operation it owns; a write, or `Enable`, turns it on again; its reset turns it
/// on, as darktable's does.
#[test]
fn a_tool_on_by_default_is_on_until_turned_off_and_its_reset_turns_it_on() {
    let image = testing::image();
    let mut edit = Edit::default();
    assert!(edit.is_on(&Sample));
    edit.set_control(
        &Sample,
        "brightness",
        ControlValue::Number(0.5),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let values = edit.tool("sample").unwrap().clone();
    assert!(!values.enabled() && !values.disabled());
    let operations = |edit: &Edit| -> Vec<&str> {
        let bound = instances(edit, OPERATIONS, TOOLS, &image);
        (bound.instances.iter())
            .map(|instance| instance.operation.manifest().id)
            .collect()
    };
    let every = operations(&Edit::default());
    assert!(every.contains(&"exposure"));
    edit.enable(&Sample, false).unwrap();
    assert!(!edit.is_on(&Sample) && !edit.is_empty());
    assert_eq!(edit.tool("sample").unwrap().number("brightness"), Some(0.5));
    let without: Vec<&str> = (every.iter().copied())
        .filter(|id| *id != "exposure")
        .collect();
    assert_eq!(operations(&edit), without);
    let mut off = Edit::default();
    off.enable(&Sample, false).unwrap();
    assert!(!off.is_empty());
    assert_eq!(operations(&off), without);
    let mut on = edit.clone();
    on.enable(&Sample, true).unwrap();
    assert_eq!(on.tool("sample"), Some(&values));
    let mut written = edit.clone();
    written
        .set_control(
            &Sample,
            "brightness",
            ControlValue::Number(0.5),
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
    assert!(written.is_on(&Sample));
    edit.reset_tool(&Sample);
    assert!(edit.is_on(&Sample) && edit.is_empty());
    off.enable(&Sample, true).unwrap();
    assert!(off.is_empty());
}

/// Resetting one coordinate of White balance's view while it is off, the other still
/// off its default, keeps it off, as resetting a control does (decision 115): the
/// other coordinate is kept.
#[test]
fn resetting_a_coordinate_of_a_tool_off_keeps_it_off() {
    use apertrust_tools::processing::white_balance::WhiteBalance;
    let image = apertrust_tools::testing::image();
    let mut held = Held::default();
    let mut edit = Edit::default();
    let number = |value| ControlValue::Number(value);
    edit.set_coordinate(
        &mut held,
        &WhiteBalance,
        "temperature",
        number(4000.0),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    edit.set_coordinate(
        &mut held,
        &WhiteBalance,
        "tint",
        number(1.2),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    edit.enable(&WhiteBalance, false).unwrap();
    edit.reset_coordinate(
        &mut held,
        &WhiteBalance,
        "temperature",
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    assert!(!edit.is_on(&WhiteBalance));
    let values = edit.tool("white_balance").unwrap();
    assert!(values.disabled());
    let view = &WhiteBalance.definition().views[0];
    let tint = edit
        .coordinates(
            &held,
            &WhiteBalance,
            view,
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
    assert!((tint[1] - 1.2).abs() < 1e-3, "{tint:?}");
}

/// An always-on tool is refused `Enable` (decision 115) and stays on.
#[test]
fn an_always_on_tool_is_refused_enable() {
    use apertrust_tools::processing::output_colour_profile::OutputColourProfile;
    let mut edit = Edit::default();
    assert_eq!(
        edit.enable(&OutputColourProfile, false),
        Err(EditError::AlwaysOn("output_colour_profile"))
    );
    assert!(edit.is_on(&OutputColourProfile) && edit.is_empty());
}

/// A preset row's option takes the tool's follow writes only where its row declares it
/// (`PresetRow::follows`), in the same change: Following's grain writes its size, which
/// Sample's look, writing grain and size itself, never takes, and the look of
/// `Follow::Look`, writing grain alone, does.
#[test]
fn a_preset_row_that_follows_takes_the_follow_writes_and_another_none() {
    use apertrust_tools::testing::{Follow, Following};
    let image = testing::image();
    let size = |edit: &Edit| {
        edit.tool("sample")
            .and_then(|tool| tool.get("size").cloned())
    };
    // Sample's grainy writes grain 50 and size coarse: no follow rewrites its size.
    let mut edit = Edit::default();
    edit.apply_preset(
        &Following(Follow::Size),
        "look",
        "grainy",
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    assert_eq!(size(&edit), Some(ControlValue::Choice(2)));
    // Coarse writes grain 60 alone, and its follow write sets size coarse with it.
    let mut edit = Edit::default();
    edit.apply_preset(
        &Following(Follow::Look),
        "look",
        "coarse",
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let grain = edit
        .tool("sample")
        .and_then(|tool| tool.get("grain").cloned());
    assert_eq!(grain, Some(ControlValue::Number(60.0)));
    assert_eq!(size(&edit), Some(ControlValue::Choice(2)));
    // Untouched moves nothing, so nothing follows.
    let mut edit = Edit::default();
    edit.apply_preset(
        &Following(Follow::Look),
        "look",
        "untouched",
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    assert_eq!(size(&edit), None);
}

/// An instance's number and the parameters it sets.
type Numbered = (u32, Vec<(String, Value)>);

/// Each rgb curve instance planned for `edit` with Stacked alone, two instances of one
/// operation (decision 140): its number and the parameters it sets; and the passes a plan
/// of them runs.
fn planned_curves(edit: &Edit) -> (Vec<Numbered>, usize) {
    let tools: &[&dyn ProcessingTool] = &[&Stacked];
    let curves: Vec<Instance> = instances(edit, OPERATIONS, tools, &testing::image())
        .all()
        .unwrap()
        .into_iter()
        .filter(|instance| instance.operation.manifest().id == "rgbcurve")
        .collect();
    let planned = (curves.iter())
        .map(|instance| {
            let params = (instance.params.iter())
                .map(|(name, value)| (name.to_owned(), value.clone()))
                .collect();
            (instance.number, params)
        })
        .collect();
    let (image, input) = (
        ImageContext::full(4, 4),
        apertrust_plugin::ImageDesc::rgba(4, 4),
    );
    let limits = crate::pipeline::Limits::NONE;
    let pipe = crate::pipeline::Pipe::Export;
    let plan = crate::pipeline::plan(&curves, &image, input, pipe, &limits).unwrap();
    (planned, plan.passes().count())
}

/// An instance past an operation's first (decision 140) runs only while its tool's
/// binding sets one of its parameters, after the first: at its defaults it adds no pass,
/// while the switched tool on runs the first at the operation's defaults.
#[test]
fn an_instance_at_its_defaults_adds_no_pass() {
    let image = testing::image();
    let mut edit = Edit::default();
    assert_eq!(planned_curves(&edit), (Vec::new(), 0));
    // On at every default: the first instance alone, at the operation's defaults.
    for control in ["luma", "rgb"] {
        edit.set_control(
            &Stacked,
            control,
            ControlValue::Number(1.0),
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
        assert_eq!(planned_curves(&edit), (vec![(0, Vec::new())], 1));
    }
    // The second instance off its defaults runs after the first, with its own values.
    edit.set_control(
        &Stacked,
        "rgb",
        ControlValue::Number(0.8),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let top = |y: f32| ("curve_nodes_0_1_y".to_owned(), Value::Float(y));
    let second = (
        1,
        vec![top(0.8), ("preserve_colors".to_owned(), Value::Choice(0))],
    );
    assert_eq!(
        planned_curves(&edit),
        (vec![(0, Vec::new()), second.clone()], 2)
    );
    edit.set_control(
        &Stacked,
        "luma",
        ControlValue::Number(0.9),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    assert_eq!(
        planned_curves(&edit),
        (vec![(0, vec![top(0.9)]), second], 2)
    );
    // Back at its default, the second adds no pass again.
    edit.reset_control(&Stacked, "rgb").unwrap();
    assert_eq!(planned_curves(&edit), (vec![(0, vec![top(0.9)])], 1));
    edit.reset_tool(&Stacked);
    assert_eq!(planned_curves(&edit), (Vec::new(), 0));
}

/// Dynamic range runs its chosen method's operation alone (decision 142): AgX's `agx` at
/// first, Sigmoid's `sigmoid` once Method holds it, at darktable's defaults where nothing
/// of Sigmoid's is moved, `agx` then left out; each method's values are kept, so AgX's
/// come back with it; turned off, neither runs.
#[test]
fn dynamic_range_runs_its_chosen_method_s_operation_alone() {
    use apertrust_tools::processing::dynamic_range::{DynamicRange, METHOD, METHODS};
    let image = testing::image();
    let tools: &[&dyn ProcessingTool] = &[&DynamicRange];
    let planned = |edit: &Edit| -> Vec<(&'static str, Vec<(String, Value)>)> {
        let bound = instances(edit, OPERATIONS, tools, &image).all().unwrap();
        (bound.into_iter())
            .filter(|i| ["agx", "sigmoid"].contains(&i.operation.manifest().id))
            .map(|i| {
                let params = i
                    .params
                    .iter()
                    .map(|(n, v)| (n.to_owned(), v.clone()))
                    .collect();
                (i.operation.manifest().id, params)
            })
            .collect()
    };
    let method = |id: &str| {
        let index = METHODS.iter().position(|m| *m == id).unwrap();
        ControlValue::Choice(index as u32)
    };
    let mut edit = Edit::default();
    assert_eq!(planned(&edit), [("agx", Vec::new())]);
    let contrast = ControlValue::Number(4.0);
    edit.set_control(
        &DynamicRange,
        "agx_contrast",
        contrast,
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let agx = planned(&edit);
    assert_eq!(agx.len(), 1);
    assert_eq!(agx[0].0, "agx");
    // Sigmoid chosen at its defaults: `sigmoid` at darktable's, `agx` left out.
    edit.set_control(
        &DynamicRange,
        METHOD,
        method("sigmoid"),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    assert_eq!(planned(&edit), [("sigmoid", Vec::new())]);
    let sigmoid_contrast = ControlValue::Number(2.0);
    edit.set_control(
        &DynamicRange,
        "sigmoid_contrast",
        sigmoid_contrast,
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let contrast = vec![("middle_grey_contrast".to_owned(), Value::Float(2.0))];
    assert_eq!(planned(&edit), [("sigmoid", contrast)]);
    // A switch back gives AgX's values back.
    edit.set_control(
        &DynamicRange,
        METHOD,
        method("agx"),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    assert_eq!(planned(&edit), agx);
    // Turned off, neither method's operation runs.
    edit.set_control(
        &DynamicRange,
        METHOD,
        method("sigmoid"),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    edit.enable(&DynamicRange, false).unwrap();
    assert_eq!(planned(&edit), []);
}

/// Dynamic range's reset keeps the edit's method (decision 142), as darktable's reset of
/// sigmoid stays on sigmoid: a Sigmoid edit stays Sigmoid and an AgX one AgX, every other
/// control at its default, unmarked, and the tool on again.
#[test]
fn dynamic_range_s_reset_keeps_its_method() {
    use apertrust_tools::processing::dynamic_range::{DynamicRange, METHOD, METHODS};
    let image = testing::image();
    let method = |id: &str| {
        let index = METHODS.iter().position(|m| *m == id).unwrap();
        ControlValue::Choice(index as u32)
    };
    for id in ["sigmoid", "agx"] {
        let mut edit = Edit::default();
        edit.set_control(
            &DynamicRange,
            METHOD,
            method(id),
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
        let contrast = ControlValue::Number(2.0);
        edit.set_control(
            &DynamicRange,
            "sigmoid_contrast",
            contrast.clone(),
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
        edit.set_control(
            &DynamicRange,
            "agx_contrast",
            contrast,
            &image,
            &Base::new(OPERATIONS, &image),
        )
        .unwrap();
        edit.enable(&DynamicRange, false).unwrap();
        edit.reset_tool(&DynamicRange);
        let mut kept = ToolValues::new();
        kept.set(METHOD, method(id));
        assert_eq!(edit.tool(DYNAMIC_RANGE), Some(&kept), "{id}");
        let bound = instances(&edit, OPERATIONS, &[&DynamicRange], &image).all();
        let planned: Vec<_> = (bound.unwrap().into_iter())
            .filter(|i| ["agx", "sigmoid"].contains(&i.operation.manifest().id))
            .map(|i| (i.operation.manifest().id, i.params.iter().count()))
            .collect();
        assert_eq!(planned, [(id, 0)], "{id}");
    }
}

/// [`Stacked`] placing its operation at its second slot (decision 151), as Curves' Works
/// on Final tones does.
struct Moved;

impl ProcessingTool for Moved {
    fn definition(&self) -> &'static ProcessingDefinition {
        Stacked.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        Stacked.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Stacked.bind(values, image, base)
    }

    fn second_slot(&self, _: &ToolValues) -> bool {
        true
    }
}

/// An instance's operation, number and the slot it runs at.
type Placed = (&'static str, u32, String);

/// A tool placing its operation at its second slot moves every instance of it there,
/// together, in their numbers' order, after the tone mapper, and the instances come in the
/// order they run (decision 151); at its first, as before; off, neither.
#[test]
fn a_tool_s_second_slot_moves_all_of_its_instances_after_the_tone_mapper() {
    let image = testing::image();
    let mut edit = Edit::default();
    edit.set_control(
        &Stacked,
        "luma",
        ControlValue::Number(0.9),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    edit.set_control(
        &Stacked,
        "rgb",
        ControlValue::Number(0.8),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let planned = |tool: &dyn ProcessingTool, edit: &Edit| -> Vec<Placed> {
        let tools = [tool];
        let bound = instances(edit, OPERATIONS, &tools, &image).all().unwrap();
        (bound.iter())
            .map(|i| (i.operation.manifest().id, i.number, i.slot().to_string()))
            .collect()
    };
    let around = |planned: &[Placed]| -> Vec<Placed> {
        let ids = ["channelmixerrgb", "rgbcurve", "agx", "colorout"];
        (planned.iter())
            .filter(|(id, _, _)| ids.contains(id))
            .cloned()
            .collect()
    };
    let at = |id, number, slot: &str| (id, number, slot.to_owned());
    let calibration = at("channelmixerrgb", 0, "working space 28.5");
    let (agx, colorout) = (
        at("agx", 0, "working space 45.5"),
        at("colorout", 0, "display 70"),
    );
    assert_eq!(
        around(&planned(&Stacked, &edit)),
        [
            calibration.clone(),
            at("rgbcurve", 0, "working space 42"),
            at("rgbcurve", 1, "working space 42"),
            agx.clone(),
            colorout.clone(),
        ]
    );
    let moved = planned(&Moved, &edit);
    assert_eq!(
        around(&moved),
        [
            calibration,
            agx,
            at("rgbcurve", 0, "working space 46.2"),
            at("rgbcurve", 1, "working space 46.2"),
            colorout,
        ]
    );
    // Every instance in the order it runs.
    let bound = instances(&edit, OPERATIONS, &[&Moved], &image)
        .all()
        .unwrap();
    assert!(
        (bound.windows(2)).all(|pair| pair[0].slot().pipeline_order(&pair[1].slot()).is_le()),
        "{moved:?}"
    );
    // Off, neither place runs it.
    edit.enable(&Stacked, false).unwrap();
    assert_eq!(planned(&Moved, &edit), planned(&Stacked, &Edit::default()));
}

/// The edit's order of operations ([`Bound::order`]) places each at the slot its tool
/// places it (decision 151), planned or not: `rgbcurve` before the tone mappers for a tool
/// at its first slot, after filmic rgb for one at its second, even off, where no instance
/// of it runs; every other operation in its own place.
#[test]
fn the_order_places_each_operation_where_its_tool_places_it() {
    let image = testing::image();
    let mut edit = Edit::default();
    edit.set_control(
        &Stacked,
        "luma",
        ControlValue::Number(0.9),
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let order = |tool: &dyn ProcessingTool, edit: &Edit| -> Vec<&'static str> {
        let kept = ["rgbcurve", "rgblevels", "agx", "filmicrgb", "colorout"];
        let bound = instances(edit, OPERATIONS, &[tool], &image);
        (bound.order.into_iter())
            .filter(|id| kept.contains(id))
            .collect()
    };
    let first = ["rgbcurve", "rgblevels", "agx", "filmicrgb", "colorout"];
    let second = ["rgblevels", "agx", "filmicrgb", "rgbcurve", "colorout"];
    assert_eq!(order(&Stacked, &edit), first);
    assert_eq!(order(&Moved, &edit), second);
    edit.enable(&Stacked, false).unwrap();
    assert_eq!(order(&Moved, &edit), second);
    let all = instances(&edit, OPERATIONS, &[&Moved], &image).order;
    assert_eq!(all.len(), OPERATIONS.len());
}
