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

//! What the engine holds every tool to (decisions 4 and 28): a definition that holds
//! together, one owner per operation parameter, parameters that exist, pickers that read
//! operations the tool drives as they can (decision 79), and a binding that sets only
//! what its tool owns, within the schema. The session accepts tools with [`accept`]
//! and leaves out the rest; the tests sweep every built-in tool's binding with
//! [`sweep`]. Beside [`owner`], the tool that owns a parameter, [`drivers`] finds the
//! controls whose binding moves one.

use std::collections::BTreeSet;

use apertrust_base::wire::Id;
use apertrust_plugin::{
    ImageContext, Kind, Operation, ParamError, ParamValues, Stage, Value, text,
};
use serde::{Deserialize, Serialize};

use crate::definition::{
    Computed, ControlKind, DefinitionError, End, MAX_POINTS, ProcessingDefinition, Row, Space,
};
use crate::mapping::{Map, Params};
use crate::{
    Base, Control, ControlValue, Controls, Owned, ProcessingTool, Range, Setting, ToolValues,
};

/// A number control's range while the tool's controls hold `values`, every control,
/// as the session reports it (decision 30): the tool's [`ProcessingTool::range`] where it
/// holds inside the definition's ([`Range::holds_inside`]), else `Err` with the
/// definition's, where the tool gives none or one that does not hold. `None` for a
/// control that is no number. A tool's code may panic, which a caller that must go on,
/// as the session, guards against.
pub fn range(
    tool: &dyn ProcessingTool,
    control: &str,
    values: &Controls,
) -> Option<Result<Range, Range>> {
    let definition = tool.definition().range(control)?;
    Some(match tool.range(control, values) {
        Some(range) if range.holds_inside(&definition) => Ok(range),
        _ => Err(definition),
    })
}

/// The writes that bring every number control of `tool` back inside its range while
/// the controls hold `values`, every control, the edit's over the defaults (decision
/// 30): each number outside its [`range`], the definition's where the tool's does not
/// hold, written at the range's nearer end, from `values` as they are, in one pass. A
/// control not ported takes only its default, which its range always holds, and is left
/// alone. Empty while every number is inside. The edit writes them in the same change,
/// and the app's pending display shows them, so both clamp alike.
pub fn clamp(tool: &dyn ProcessingTool, values: &Controls) -> Controls {
    let mut writes = Controls::new();
    for control in tool.definition().controls {
        let (Some(ControlValue::Number(value)), false) = (values.get(control.id), control.unported)
        else {
            continue;
        };
        let Some(range) = range(tool, control.id, values).map(|r| r.unwrap_or_else(|d| d)) else {
            continue;
        };
        if !range.contains(*value) {
            writes.set(control.id, ControlValue::Number(range.clamp(*value)));
        }
    }
    writes
}

/// What is wrong with `listed` as the options the choice `control` lists on a photo whose
/// default for it is `default` (decision 30): no option, one the control lacks, one twice
/// or out of the definition's order, or a list without the default. `None` when it holds,
/// and for a control that is no choice, which lists nothing.
pub fn listed(control: &Control, listed: &[&str], default: &ControlValue) -> Option<String> {
    let ControlKind::Choice { options, .. } = control.kind else {
        return None;
    };
    let id = control.id;
    let mut at = Vec::with_capacity(listed.len());
    for option in listed {
        match options.iter().position(|o| o == option) {
            Some(i) => at.push(i),
            None => return Some(format!("{id} lists {option}, which it lacks")),
        }
    }
    if at.is_empty() {
        return Some(format!("{id} lists no option"));
    }
    if !at.windows(2).all(|pair| pair[0] < pair[1]) {
        return Some(format!("{id} lists an option twice or out of order"));
    }
    match default {
        ControlValue::Choice(i) if at.contains(&(*i as usize)) => None,
        _ => Some(format!("{id} lists no option for its default")),
    }
}

/// Whether a photo that lists `listed` for the choice `control` lists only the option
/// `value` holds, so the choice can change nothing there and is unavailable (decision
/// 30), as a monochrome sensor's one demosaic method. False for a control that is no
/// choice.
pub fn lists_only(control: &Control, listed: &[&str], value: &ControlValue) -> bool {
    match (control.kind, value) {
        (ControlKind::Choice { options, .. }, ControlValue::Choice(i)) => {
            listed.len() == 1 && options.get(*i as usize) == listed.first()
        }
        _ => false,
    }
}

/// Why a tool is left out, or a setting refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ToolError {
    #[error(transparent)]
    Definition(#[from] DefinitionError),
    #[error("another tool is called {0}")]
    Duplicate(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("there is no operation {0}")]
    UnknownOperation(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{operation} has no parameter {param}")]
    UnknownParam {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        param: Id,
    },
    #[error("{operation}.{param} is already owned by {owner}")]
    OwnedTwice {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        param: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        owner: Id,
    },
    #[error("its binding sets {operation}.{param}, which it does not own")]
    NotOwned {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        param: Id,
    },
    #[error("its binding sets {operation}: {source}")]
    Param {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        source: ParamError,
    },
    /// A bug in the tool: its defaults or its binding panicked.
    #[error("its binding failed: {0}")]
    Panicked(String),
    /// A switched tool owning a parameter of an operation every photo runs, which it
    /// could not leave untouched while off (decision 32).
    #[error("it is switched but owns {operation}.{param}, of an operation every photo runs")]
    SwitchedOverBase {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        param: Id,
    },
    /// A tool both switched and always on (decision 115): darktable's module is either
    /// off on a new photo or has no on/off button.
    #[error("it is switched and always on, two kinds at once")]
    SwitchedAndAlwaysOn,
    /// A text control that maps no text parameter of its most bytes as it is, in one row
    /// of the tool's mapping table (decisions 169 and 171): the session finds the parameter
    /// whose choices its operation lists, and writes a choice's follow writes, through
    /// that row.
    #[error("its text control {control} maps no text parameter of its most bytes as it is")]
    TextBinding {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
    },
    /// A computed value of an operation the tool owns no parameter of (decision 87), a
    /// row's or one a compute end item reads.
    #[error(
        "its computed value {computed} is an operation's, {operation}, which it owns no parameter of"
    )]
    ComputedOperation {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        computed: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
    },
    /// A picker reading an operation the tool owns no parameter of (decision 79).
    #[error("its picker {picker} reads {operation}, which it owns no parameter of")]
    PickerOperation {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        picker: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
    },
    /// An Adjust photo mode putting on the photo the controls of an operation the tool owns
    /// no parameter of (decision 124).
    #[error("its photo mode {mode} is of {operation}, which it owns no parameter of")]
    AdjustOperation {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        mode: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
    },
    /// An Adjust photo mode reading a readout its operation's manifest does not list as
    /// taking places (decision 139): one it lacks, another operation's, or a whole-image
    /// one.
    #[error("its photo mode {mode} reads {readout}, which {operation} does not measure at places")]
    ModeReadout {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        mode: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        readout: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
    },
    /// A picker reading a mosaic other than in its operation's space or denoised, which
    /// darktable's 4-channel conversions and B-spline cannot (decision 79).
    #[error("its picker {0} reads a mosaic, which it can only in its own space and not denoised")]
    PickerMosaic(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A readout of an operation the tool owns no parameter of, and that no tool listed
    /// before it whose auto adjust its own excludes declares (decision 156), or that the
    /// operation's manifest does not declare, or declared twice (decision 19).
    #[error("its readout {readout} is no readout of {operation}'s it may declare")]
    ReadoutOperation {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        readout: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
    },
    /// Its auto adjust and another tool's, `{0}`, one excluding the other's and not the
    /// other way round (decision 143).
    #[error("its auto adjust and {0}'s exclude each other on one side only")]
    AutoAdjustOneSided(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// An auto adjust handing back an option `tool`'s `control` does not offer: no choice
    /// of the tool, or none with that option (decision 143).
    #[error("an auto adjust hands back {tool}'s {control} at {option}, which it does not offer")]
    HandBack {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        option: Id,
    },
    /// A note an operation the tool owns lists in its manifest, with no warning line of
    /// its id in the tool, or one the tool doesn't say a note turns on
    /// ([`ProcessingTool::noted`]) (decision 171): the note would be given and never
    /// shown, or shown and never said as it begins.
    #[error("{operation}'s note {note} has no warning line in the tool")]
    NoteWithoutLine {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        note: Id,
    },
    /// A warning line the tool says a note turns on ([`ProcessingTool::noted`]) that is
    /// no warning line of the tool, or that no operation it owns lists as a note in its
    /// manifest (decision 171): the line would never be turned on.
    #[error("its warning line {0} is turned on by a note no operation it owns lists")]
    LineWithoutNote(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    /// A view of an operation the tool owns no parameter of, or that the operation's
    /// manifest does not list (decision 107).
    #[error("its view {view} is no view {operation} shows")]
    ViewOperation {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        view: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
    },
}

/// A tool left out, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Rejected {
    pub tool: &'static str,
    pub error: ToolError,
}

/// The tools that hold, in order, and the others with what is wrong with them. A
/// parameter belongs to the first tool that owns it; a later one that owns it too is
/// left out whole, so a faulty tool never takes a parameter.
pub fn accept<'m>(
    tools: &[&'m dyn ProcessingTool],
    operations: &[&dyn Operation],
) -> (Vec<&'m dyn ProcessingTool>, Vec<Rejected>) {
    let mut accepted: Vec<&'m dyn ProcessingTool> = Vec::new();
    let mut rejected = Vec::new();
    for &tool in tools {
        match admit(tool, &accepted, operations) {
            Ok(()) => accepted.push(tool),
            Err(error) => rejected.push(Rejected {
                tool: tool.definition().tool.id,
                error,
            }),
        }
    }
    (accepted, rejected)
}

fn admit(
    tool: &dyn ProcessingTool,
    accepted: &[&dyn ProcessingTool],
    operations: &[&dyn Operation],
) -> Result<(), ToolError> {
    let definition = tool.definition();
    definition.check()?;
    if definition.switched && definition.always_on {
        return Err(ToolError::SwitchedAndAlwaysOn);
    }
    if accepted
        .iter()
        .any(|other| other.definition().tool.id == definition.tool.id)
    {
        return Err(ToolError::Duplicate(definition.tool.id));
    }
    // Two tools' auto adjusts exclude each other both ways, and a hand-back sets an option
    // the other tool offers (decision 143).
    for other in accepted {
        let other = other.definition();
        if definition.excludes(other.tool.id) != other.excludes(definition.tool.id) {
            return Err(ToolError::AutoAdjustOneSided(other.tool.id));
        }
        hands_back(definition, other)?;
        hands_back(other, definition)?;
    }
    let owns = tool.owns();
    for (
        i,
        &Owned {
            operation,
            param,
            instance,
        },
    ) in owns.iter().enumerate()
    {
        let found = operations
            .iter()
            .find(|candidate| candidate.manifest().id == operation)
            .ok_or(ToolError::UnknownOperation(operation))?;
        if found.schema().param(param).is_none() {
            return Err(ToolError::UnknownParam { operation, param });
        }
        if definition.switched && found.manifest().default_enabled {
            return Err(ToolError::SwitchedOverBase { operation, param });
        }
        let owner = if owns[..i].contains(&owns[i]) {
            Some(definition.tool.id)
        } else {
            owner(accepted, operation, param, instance).map(|other| other.definition().tool.id)
        };
        if let Some(owner) = owner {
            return Err(ToolError::OwnedTwice {
                operation,
                param,
                owner,
            });
        }
    }
    text_bindings(definition, operations)?;
    notes_have_lines(tool, operations)?;
    for row in definition.rows() {
        if let Row::Computed(Computed { id, operation, .. }) = row
            && !owns.iter().any(|owned| owned.operation == *operation)
        {
            return Err(ToolError::ComputedOperation {
                computed: id,
                operation,
            });
        }
    }
    reads_owned(definition, owns)?;
    for picker in definition.pickers {
        let operation = picker.operation;
        let picked = || ToolError::PickerOperation {
            picker: picker.id,
            operation,
        };
        if !owns.iter().any(|owned| owned.operation == operation) {
            return Err(picked());
        }
        let found = operations
            .iter()
            .find(|candidate| candidate.manifest().id == operation)
            .ok_or_else(picked)?;
        let mosaic = found.manifest().slot.stage == Stage::Raw;
        if mosaic && (picker.space != Space::Operation || picker.denoise) {
            return Err(ToolError::PickerMosaic(picker.id));
        }
    }
    for (i, readout) in definition.readouts.iter().enumerate() {
        let operation = readout.operation;
        let declared = operations
            .iter()
            .find(|candidate| candidate.manifest().id == operation)
            .is_some_and(|found| found.manifest().readout(readout.id).is_some());
        // Its own operation's, or one a tool listed before it whose auto adjust its own
        // excludes declares, so the two read one count, as Colour Calibration reads White
        // balance's (decision 156).
        let owned = owns.iter().any(|owned| owned.operation == operation)
            || (accepted.iter())
                .filter(|other| definition.excludes(other.definition().tool.id))
                .any(|other| other.definition().readouts.contains(readout));
        let twice = definition.readouts[..i].iter().any(|r| r.id == readout.id);
        if !declared || !owned || twice {
            return Err(ToolError::ReadoutOperation {
                readout: readout.id,
                operation,
            });
        }
    }
    // A view is shown by an operation the tool owns, whose manifest lists it (decision
    // 107).
    for view in definition.views_shown() {
        let operation = view.operation;
        let listed = operations
            .iter()
            .find(|candidate| candidate.manifest().id == operation)
            .is_some_and(|found| (found.manifest().views.iter()).any(|v| v.id == view.id));
        if !listed || !owns.iter().any(|owned| owned.operation == operation) {
            return Err(ToolError::ViewOperation {
                view: view.id,
                operation,
            });
        }
    }
    for adjust in definition.adjust {
        let operation = adjust.operation;
        if !owns.iter().any(|owned| owned.operation == operation) {
            return Err(ToolError::AdjustOperation {
                mode: adjust.id,
                operation,
            });
        }
        // A mode that reads measures its own operation at its places (decision 139).
        if let Some(readout) = adjust.reads {
            let at_places = (operations.iter())
                .find(|candidate| candidate.manifest().id == operation)
                .and_then(|found| found.manifest().readout(readout))
                .is_some_and(|declared| declared.places > 0);
            if !at_places {
                return Err(ToolError::ModeReadout {
                    mode: adjust.id,
                    readout,
                    operation,
                });
            }
        }
    }
    Ok(())
}

/// Whether each note the manifests of the operations `tool` owns list has a warning line of
/// its id in the tool, which the tool says a note turns on, and each warning line the tool says a note turns on
/// ([`ProcessingTool::noted`]) is one of its lines that such a manifest lists (decision
/// 171). The session turns on the warning of a note's id, so a note with no line is never
/// shown, and a line no note names is never on.
fn notes_have_lines(
    tool: &dyn ProcessingTool,
    operations: &[&dyn Operation],
) -> Result<(), ToolError> {
    let lines = tool.definition().warning_lines();
    let owns = tool.owns();
    let listed = || {
        (operations.iter())
            .filter(|found| {
                owns.iter()
                    .any(|owned| owned.operation == found.manifest().id)
            })
            .flat_map(|found| {
                let operation = found.manifest().id;
                found
                    .manifest()
                    .notes
                    .iter()
                    .map(move |note| (operation, *note))
            })
    };
    for (operation, note) in listed() {
        if !lines.contains(&note) || !tool.noted().contains(&note) {
            return Err(ToolError::NoteWithoutLine { operation, note });
        }
    }
    for &line in tool.noted() {
        if !lines.contains(&line) || !listed().any(|(_, note)| note == line) {
            return Err(ToolError::LineWithoutNote(line));
        }
    }
    Ok(())
}

/// Whether `from`'s auto adjust hands back to `to` only an option `to`'s choice control
/// offers ([`crate::HandBack`]).
fn hands_back(from: &ProcessingDefinition, to: &ProcessingDefinition) -> Result<(), ToolError> {
    let backs = (from.auto_adjust_excludes.iter())
        .filter(|excluded| excluded.tool == to.tool.id)
        .filter_map(|excluded| excluded.hand_back);
    for back in backs {
        let offered = to.control(back.control).is_some_and(|control| {
            matches!(control.kind, ControlKind::Choice { options, .. } if options.contains(&back.option))
        });
        if !offered {
            return Err(ToolError::HandBack {
                tool: to.tool.id,
                control: back.control,
                option: back.option,
            });
        }
    }
    Ok(())
}

/// The tool among `tools` that owns `operation.param` of the operation's instance
/// `instance` (decision 140).
pub fn owner<'m>(
    tools: &[&'m dyn ProcessingTool],
    operation: &str,
    param: &str,
    instance: u32,
) -> Option<&'m dyn ProcessingTool> {
    tools.iter().copied().find(|tool| {
        tool.owns().iter().any(|owned| {
            owned.operation == operation && owned.param == param && owned.instance == instance
        })
    })
}

/// The number controls of `tool` whose change moves `operation.param`, the first
/// instance's, on `image`: through the tool's own binding, a control moved to an end of its
/// range other than its default changes the value the binding sets for the parameter, or
/// the operation's own where it sets none, from the tool's defaults on, or from them with
/// one option of a choice chosen, one drawn disabled included, which still binds where a
/// photo holds it (Lens Correction's Lensfun database, bound by the tests' tool), so that
/// a control of a method the defaults do not choose, as Dynamic Range's Sigmoid controls,
/// is found. For a client that holds a
/// parameter and needs the control that drives it, as `preview --zoom --change` does: one
/// is the control, none means no number control drives it, several that none is the one.
/// Controls in the definition's order.
pub fn drivers(
    tool: &dyn ProcessingTool,
    operations: &[&dyn Operation],
    image: &ImageContext,
    operation: &str,
    param: &str,
) -> Vec<&'static Control> {
    let definition = tool.definition();
    let base = Base::new(operations, image);
    let defaults = tool.defaults(image, &base);
    // What the binding makes of the parameter for `values`.
    let bound = |values: &ToolValues| {
        let set = tool.bind(&values.off_defaults(&defaults), image, &base);
        (set.iter())
            .find(|set| set.operation == operation && set.param == param && set.instance == 0)
            .map(|set| set.value.clone())
            .or_else(|| base.get(operation, param))
    };
    // The tool on at its defaults, and with each option of each choice chosen.
    let mut on = ToolValues::new();
    on.set_on(definition, true);
    let mut starts = vec![on.clone()];
    for control in definition.controls {
        if let ControlKind::Choice { options, .. } = control.kind {
            for index in 0..options.len() {
                if defaults.get(control.id) != Some(&ControlValue::Choice(index as u32)) {
                    let mut start = on.clone();
                    start.set(control.id, ControlValue::Choice(index as u32));
                    starts.push(start);
                }
            }
        }
    }
    let starts: Vec<_> = starts
        .into_iter()
        .map(|start| (bound(&start), start))
        .collect();
    (definition.controls.iter())
        .filter(|control| matches!(control.kind, ControlKind::Number { .. }))
        .filter(|control| {
            let range = tool.range(control.id, &defaults);
            let default = defaults.get(control.id);
            (range.iter())
                .flat_map(|range| [range.min, range.max])
                .map(ControlValue::Number)
                .filter(|end| default != Some(end))
                .any(|end| {
                    starts.iter().any(|(at_start, start)| {
                        let mut moved = start.clone();
                        moved.set(control.id, end.clone());
                        bound(&moved) != *at_start
                    })
                })
        })
        .collect()
}

/// Whether `tool` may set what `setting` sets: a parameter it owns, of the instance it
/// owns it of, of one of `operations`, with a value its schema takes.
pub fn setting(
    tool: &dyn ProcessingTool,
    operations: &[&dyn Operation],
    setting: &Setting,
) -> Result<(), ToolError> {
    let &Setting {
        operation,
        param,
        instance,
        ..
    } = setting;
    let owned = Owned {
        operation,
        param,
        instance,
    };
    if !tool.owns().contains(&owned) {
        return Err(ToolError::NotOwned { operation, param });
    }
    let schema = operations
        .iter()
        .find(|candidate| candidate.manifest().id == operation)
        .ok_or(ToolError::UnknownOperation(operation))?
        .schema();
    schema
        .param(param)
        .ok_or(ToolError::UnknownParam { operation, param })?
        .check(&setting.value)
        .map_err(|source| ToolError::Param { operation, source })
}

/// The parameters whose default a switched tool's control, made explicit, binds one
/// f32 step away, as a percentage darktable's slider shows divided by 100 in f32 does:
/// Colour Balance's two fulcrums at 18.45 %, which bind 0.18450001 for darktable's
/// 0.1845 (its row B6). The render is exact all the same: a tool on at its defaults
/// binds no value, so its operations run at their own defaults.
pub const ONE_STEP_FROM_DEFAULT: [(&str, &str); 2] = [
    ("colorbalancergb", "grey_fulcrum"),
    ("colorbalancergb", "mask_grey_fulcrum"),
];

/// What is wrong with a switched tool's defaults on `image` (decision 32): each
/// control's default for the photo, made explicit, must bind its operations' own defaults
/// for the photo exactly, so the tool on and untouched is darktable's new instance, but
/// those of [`ONE_STEP_FROM_DEFAULT`], within one f32 step. Empty when they hold, and for a
/// tool that is not switched.
pub fn switched_defaults(
    tool: &dyn ProcessingTool,
    operations: &[&dyn Operation],
    image: &ImageContext,
) -> Vec<String> {
    if !tool.definition().switched {
        return Vec::new();
    }
    let base = Base::new(operations, image);
    let mut values = ToolValues::new();
    for (control, value) in tool.defaults(image, &base).iter() {
        values.set(control, value.clone());
    }
    values.set_enabled(true);
    tool.bind(&values, image, &base)
        .into_iter()
        .filter(|setting| {
            let default = base.get(setting.operation, setting.param);
            let one_step = ONE_STEP_FROM_DEFAULT.contains(&(setting.operation, setting.param));
            match (&default, &setting.value) {
                (Some(Value::Float(default)), Value::Float(bound)) if one_step => {
                    default.to_bits().abs_diff(bound.to_bits()) > 1
                        || default.is_sign_negative() != bound.is_sign_negative()
                }
                _ => default.as_ref() != Some(&setting.value),
            }
        })
        .map(|setting| {
            format!(
                "its defaults bind {}.{} to {}, where the operation's default is {:?}",
                setting.operation,
                setting.param,
                setting.value,
                base.get(setting.operation, setting.param),
            )
        })
        .collect()
}

/// Whether each value a field's list is cut to, and a compute end item reads, is computed by
/// an operation the tool drives ([`ToolError::ComputedOperation`]).
fn reads_owned(definition: &ProcessingDefinition, owns: &[Owned]) -> Result<(), ToolError> {
    let computes = (definition.rows().flat_map(Row::end)).filter_map(End::compute);
    let lists = (definition.rows())
        .filter_map(|row| match row {
            Row::Fields(fields) => Some(fields),
            _ => None,
        })
        .flat_map(|fields| fields.fields)
        .filter_map(|field| field.of.list())
        .flat_map(|list| list.reads);
    for read in lists.chain(computes.flat_map(|end| end.computed)) {
        if !owns.iter().any(|owned| owned.operation == read.operation) {
            return Err(ToolError::ComputedOperation {
                computed: read.id,
                operation: read.operation,
            });
        }
    }
    Ok(())
}

/// Whether each of `definition`'s text controls maps, as it is, one text parameter of the
/// same most bytes, in exactly one row of its mapping table ([`ToolError::TextBinding`]).
fn text_bindings(
    definition: &ProcessingDefinition,
    operations: &[&dyn Operation],
) -> Result<(), ToolError> {
    for control in definition.controls {
        let ControlKind::Text { max_bytes, .. } = control.kind else {
            continue;
        };
        let rows: Vec<_> = (definition.mapping.iter())
            .filter(|row| row.control == control.id)
            .collect();
        let maps_its_text = |row: &&crate::mapping::Mapping| {
            let operation = operations
                .iter()
                .find(|operation| operation.manifest().id == row.param.operation);
            let param = operation.and_then(|operation| operation.schema().param(row.param.param));
            matches!(row.map, Map::Same)
                && param.is_some_and(|param| {
                    matches!(param.kind, Kind::Text { max_bytes: bytes, .. } if bytes == max_bytes)
                })
        };
        if !matches!(&rows[..], [row] if maps_its_text(row)) {
            return Err(ToolError::TextBinding {
                control: control.id,
            });
        }
    }
    Ok(())
}

/// What [`sweep`] tries a control at, from one end of its range to the other: every
/// option of a choice but those not ported, and only its default for a control not
/// ported, since no command or edit can set anything else.
fn sweep_values(control: &Control) -> Vec<ControlValue> {
    if control.unported {
        return vec![control.default()];
    }
    match control.kind {
        ControlKind::Number { min, max, .. } => (0..=16)
            .map(|i| ControlValue::Number(min + (max - min) * i as f32 / 16.0))
            .chain([ControlValue::Number(max)])
            .collect(),
        ControlKind::Choice {
            options, unported, ..
        } => (0..options.len() as u32)
            .filter(|&i| !unported.contains(&options[i as usize]))
            .map(ControlValue::Choice)
            .collect(),
        ControlKind::Bool { .. } => vec![ControlValue::Bool(false), ControlValue::Bool(true)],
        ControlKind::Points { default } => vec![
            ControlValue::Points(default.to_vec()),
            ControlValue::Points(vec![[0.0, 0.0], [0.5, 0.75], [1.0, 1.0]]),
            ControlValue::Points(vec![[0.0, 0.1], [0.0025, 0.1], [0.997, 0.9], [1.0, 0.9]]),
            ControlValue::Points(
                (0..MAX_POINTS)
                    .map(|k| {
                        let x = k as f32 / (MAX_POINTS - 1) as f32;
                        [x, 1.0 - x]
                    })
                    .collect(),
            ),
        ],
        // The empty text, its default and one of its most bytes ending on a character of
        // two, the cut's edge (decision 169).
        ControlKind::Text { default, max_bytes } => {
            let longest = format!("{}é", "a".repeat(max_bytes.saturating_sub(2)));
            vec![
                ControlValue::Text(String::new()),
                ControlValue::Text(default.to_owned()),
                ControlValue::Text(text::cut(&longest, max_bytes).to_owned()),
            ]
        }
    }
}

/// Sweeps `tool`'s binding over `image`: at its defaults it must set nothing, but for a
/// switched tool whose being on plans nothing ([`ProcessingTool::planned_while_on`]),
/// which is bound only while on and may set what plans its operation there; with
/// each control alone across its range, and with every control at one end of its range
/// together, it must set only parameters it owns, each within its schema. With each
/// control alone across its range, its follow writes ([`ProcessingTool::follow`]) must name
/// other controls of the tool, or the control itself at its declared fallback or, where it
/// declares [`crate::Rewrite::Any`], at any value (decision 126), each within its range,
/// and some value must make them write each followed control in no row
/// ([`crate::ProcessingDefinition::followed`]); some value of each control kept with no
/// row ([`crate::ProcessingDefinition::kept`]) must bind a parameter (decision 126), unless
/// the tool says the control acts on nothing at the photo's defaults. Over the same states
/// each number's range must hold (decision 30's rules). Returns what fails, empty when the
/// binding holds.
pub fn sweep(
    tool: &dyn ProcessingTool,
    operations: &[&dyn Operation],
    image: &ImageContext,
) -> Vec<String> {
    let definition = tool.definition();
    let base = Base::new(operations, image);
    let defaults = tool.defaults(image, &base);
    let mut problems = Vec::new();
    let plans_itself = definition.switched && !tool.planned_while_on();
    if !plans_itself && !tool.bind(&ToolValues::new(), image, &base).is_empty() {
        problems.push("at its defaults it sets parameters".to_owned());
    }
    let mut tries: Vec<(String, ToolValues)> = Vec::new();
    let mut written = BTreeSet::new();
    for control in definition.controls {
        let mut binds = false;
        for value in sweep_values(control) {
            let mut values = ToolValues::new();
            let what = format!("{} {}", control.id, control.text(&value));
            let mut every = defaults.clone();
            every.set(control.id, value.clone());
            let follows = follow_problems(tool, control.id, &every, image, &what);
            problems.extend(follows.problems);
            written.extend(follows.written);
            values.set(control.id, value);
            let off = values.off_defaults(&defaults);
            binds |= !off.is_empty() && !tool.bind(&off, image, &base).is_empty();
            tries.push((what, values));
        }
        // A control kept with no row is there for what it binds (decision 126).
        // One the tool says acts on nothing at this photo's defaults is exempt, as Lens
        // Correction's Lensfun controls where its method cannot apply.
        if definition.kept.contains(&control.id)
            && tool.available(control.id, &defaults, image)
            && !binds
        {
            problems.push(format!(
                "{}: {} is kept with no row and binds nothing",
                definition.tool.id, control.id
            ));
        }
    }
    // A followed control in no row is shown by its follow writes alone, so some value
    // must make `follow` write it (decision 126).
    for found in definition.followed {
        let in_row = definition
            .rows()
            .any(|row| row.controls().contains(&found.control));
        if !in_row && !written.contains(found.control) {
            problems.push(format!(
                "{}: {} has no row and no follow write sets it",
                definition.tool.id, found.control
            ));
        }
    }
    for (what, end) in [
        ("every control at its start", 0),
        ("every control at its end", 1),
    ] {
        let mut values = ToolValues::new();
        for control in definition.controls {
            let sweep = sweep_values(control);
            let value = if end == 0 {
                &sweep[0]
            } else {
                &sweep[sweep.len() - 1]
            };
            values.set(control.id, value.clone());
        }
        tries.push((what.to_owned(), values));
    }
    let states: Vec<(String, Controls)> =
        std::iter::once(("its defaults".to_owned(), defaults.clone()))
            .chain(tries.iter().map(|(what, values)| {
                let mut every = defaults.clone();
                for (control, value) in values.values() {
                    if let Some(found) = definition.control(control) {
                        every.set(found.id, value.clone());
                    }
                }
                (what.clone(), every)
            }))
            .collect();
    problems.extend(range_problems(tool, image, &states));
    for (what, values) in tries {
        let values = values.off_defaults(&defaults);
        if values.is_empty() {
            continue;
        }
        for set in tool.bind(&values, image, &base) {
            if let Err(error) = setting(tool, operations, &set) {
                problems.push(format!("{}, {what}: {error}", definition.tool.id));
            }
        }
    }
    problems
}

/// What is wrong with `tool`'s ranges (decision 30) over `states`, the first its
/// defaults on `image`, each every control's value: at the defaults each number's track
/// and step must be the definition's; in every state its range must hold inside the
/// definition's, hold its default, stay where it is whatever its own value, and stay the
/// definition's for a control a lossless view covers; one [`clamp`] pass must bring every
/// number inside; and no preset option, its own or one the photo lists, written over the
/// defaults may need one.
fn range_problems(
    tool: &dyn ProcessingTool,
    image: &ImageContext,
    states: &[(String, Controls)],
) -> Vec<String> {
    let definition = tool.definition();
    let id = definition.tool.id;
    let mut problems = Vec::new();
    let numbers: Vec<&Control> = definition
        .controls
        .iter()
        .filter(|c| matches!(c.kind, ControlKind::Number { .. }))
        .collect();
    let viewed = |control: &str| {
        definition
            .views
            .iter()
            .any(|view| view.controls.contains(&control))
    };
    let Some((_, defaults)) = states.first() else {
        return problems;
    };
    for control in &numbers {
        let (Some(ours), Some(theirs)) = (
            definition.range(control.id),
            tool.range(control.id, defaults),
        ) else {
            continue;
        };
        if ours.soft != theirs.soft || ours.step != theirs.step {
            let c = control.id;
            problems.push(format!(
                "{id}.{c}: at its defaults its track and step are not the definition's"
            ));
        }
    }
    for (what, every) in states {
        for control in &numbers {
            let c = control.id;
            let Some(ours) = definition.range(c) else {
                continue;
            };
            let Some(range) = tool.range(c, every) else {
                problems.push(format!("{id}.{c}, {what}: gives no range"));
                continue;
            };
            if !range.holds_inside(&ours) {
                problems.push(format!(
                    "{id}.{c}, {what}: its range does not hold inside the definition's"
                ));
            }
            let mut own = every.clone();
            if let Some(default) = defaults.get(c) {
                if let ControlValue::Number(default) = default
                    && !range.contains(*default)
                {
                    problems.push(format!(
                        "{id}.{c}, {what}: its default {default} is outside"
                    ));
                }
                own.set(control.id, default.clone());
            }
            if tool.range(c, &own) != Some(range) {
                problems.push(format!(
                    "{id}.{c}, {what}: its range moves with its own value"
                ));
            }
            if viewed(c) && range != ours {
                problems.push(format!(
                    "{id}.{c}, {what}: a view covers it and its range moves"
                ));
            }
        }
        let mut clamped = every.clone();
        for (control, value) in clamp(tool, every).iter() {
            clamped.set(control, value.clone());
        }
        if !clamp(tool, &clamped).is_empty() {
            problems.push(format!("{id}, {what}: one clamp pass is not enough"));
        }
    }
    for row in definition.preset_rows {
        let listed = (row.listed.then(|| tool.listed(row.id, defaults, image)))
            .into_iter()
            .flatten()
            .map(|listed| listed.id);
        for option in row.options.iter().map(|&own| own.to_owned()).chain(listed) {
            let Some(written) = tool.preset(row.id, &option, image) else {
                continue;
            };
            let mut every = defaults.clone();
            for (control, value) in written.iter() {
                every.set(control, value.clone());
            }
            if !clamp(tool, &every).is_empty() {
                problems.push(format!("{id}.{}: {option} needs a clamp", row.id));
            }
        }
    }
    problems
}

/// The follow writes of one control's value, as [`follow_problems`] finds them.
struct Follows {
    problems: Vec<String>,
    /// Every control they write.
    written: Vec<&'static str>,
}

/// What is wrong with the follow writes of `control` taking the value `values` holds: a
/// write to the control itself, but of its declared fallback or where it may take any
/// (decision 126), to a control the tool lacks, or of a value its control cannot take;
/// and what they write.
fn follow_problems(
    tool: &dyn ProcessingTool,
    control: &str,
    values: &crate::Controls,
    image: &ImageContext,
    what: &str,
) -> Follows {
    let definition = tool.definition();
    let mut problems = Vec::new();
    let given = tool.follow(control, values, image);
    let written = given.iter().map(|(id, _)| id).collect();
    for (id, value) in given.iter() {
        let problem = match definition.control(id) {
            _ if id == control && !definition.may_rewrite(id, value) => format!("rewrites {id}"),
            None => format!("writes {id}, which it lacks"),
            Some(found) => match found.check(value) {
                Ok(()) => continue,
                Err(error) => error.to_string(),
            },
        };
        problems.push(format!(
            "{}, following {what}: {problem}",
            definition.tool.id
        ));
    }
    Follows { problems, written }
}

/// What is wrong with `tool`'s round trip through darktable's values `params` (decision
/// 51; `docs/tools/README.md`, rule 15): the tool's controls from
/// [`ProcessingTool::unbind`], on, bound again, must give back each instance `params`
/// hold, every parameter its setup reads by `reads` (an operation, a parameter and the
/// instance's stored values) at its stored value, a parameter the binding leaves unset at
/// its operation's default for the photo. A value the setup never reads renders nothing
/// and is not kept (decision 51), so `reads` leaves it out. Empty when it holds.
pub fn round_trip(
    tool: &dyn ProcessingTool,
    operations: &[&dyn Operation],
    params: &Params,
    image: &ImageContext,
    reads: &dyn Fn(&str, &str, &ParamValues) -> bool,
) -> Vec<String> {
    let definition = tool.definition();
    let id = definition.tool.id;
    let controls = match tool.unbind(params) {
        Ok(controls) => controls,
        Err(unbound) => return vec![format!("{id}: {unbound}")],
    };
    let mut values = ToolValues::new();
    for (control, value) in controls.iter() {
        values.set(control, value.clone());
    }
    values.set_on(definition, true);
    let base = Base::new(operations, image);
    let values = values.off_defaults(&tool.defaults(image, &base));
    let settings = tool.bind(&values, image, &base);
    let mut problems = Vec::new();
    for ((operation, instance), stored) in params.iter() {
        let Some(found) = operations.iter().find(|op| op.manifest().id == operation) else {
            problems.push(format!("{id}: no operation {operation}"));
            continue;
        };
        let stored = match found.schema().resolve(stored) {
            Ok(stored) => stored,
            Err(error) => {
                problems.push(format!("{id}: {operation} {instance}: {error}"));
                continue;
            }
        };
        let mut bound = base.params(operation).cloned().unwrap_or_default();
        let own = settings.iter();
        for setting in own.filter(|s| s.operation == operation && s.instance == instance) {
            bound.set(setting.param, setting.value.clone());
        }
        for (param, value) in stored.iter() {
            if reads(operation, param, &stored) && bound.get(param).as_ref() != Some(value) {
                problems.push(format!(
                    "{id}: {operation} {instance}'s {param} stored {value:?} comes back {:?}",
                    bound.get(param)
                ));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests;
