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

//! An edit (decision 28): the values of the tools it touches, and the operation
//! parameters no tool owns yet, only of operations an unedited photo runs. Nothing
//! derived is stored: [`instances`] turns an edit into what the pipeline plans, and every
//! place that builds instances goes through it (the session, export and the CLI, the
//! whole-pipeline test, the engine's tests of the default pipeline), so the viewport and
//! the export never differ and no optional operation slips into a default pipeline.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_base::wire::Id;
use apertrust_plugin::{ImageContext, Operation, Param, ParamError, ParamValues, Value};
use apertrust_tools::check::{self, ToolError};
use apertrust_tools::processing::dynamic_range::{DYNAMIC_RANGE, Method};
use apertrust_tools::{
    Base, Control, ControlError, ControlKind, ControlValue, Controls, Coordinate, LabelValue, Mark,
    Picker, ProcessingTool, Range, Rewrite, ToolValues, Unit, View,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::pipeline::Instance;

/// What the user changed, as plain data. It changes only through its checked methods (and
/// the sidecar's reader, which checks the same), so no owned parameter, nor one of an
/// operation an unedited photo does not run, gets in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edit {
    /// Each tool the edit touches, by id: the controls set and their marks.
    pub(crate) tools: BTreeMap<String, ToolValues>,
    /// Parameters no tool owns, of operations an unedited photo runs, by operation id.
    pub(crate) params: BTreeMap<String, ParamValues>,
    /// The default tools not applied: no step up to the history's end holds them in a log
    /// holding a default step, and darktable leaves them off until its workflow applies
    /// them (decision 78). Left out of the plan and reported off; derived from the log,
    /// never stored, and a tool leaves it once a change moves or applies it.
    pub(crate) unapplied: BTreeSet<String>,
}

/// What an edit held of one tool ([`Edit::tool_state`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ToolState {
    values: Option<ToolValues>,
    unapplied: bool,
}

/// A change an edit refuses, or a binding that sets what it may not.
#[derive(Debug, Clone, PartialEq, Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum EditError {
    #[error("no tool {0}")]
    UnknownTool(String),
    /// [`crate::session::Command::Enable`] on an always-on tool, one darktable gives no
    /// on/off button (decision 115, `ProcessingDefinition::always_on`).
    #[error("{0} is always on: it cannot be turned on or off")]
    AlwaysOn(#[serde(deserialize_with = "apertrust_base::wire::id")] Id),
    #[error("{tool} has no control {control}")]
    UnknownControl {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        control: String,
    },
    #[error("{tool}: {source}")]
    Control {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        source: ControlError,
    },
    /// An option of the choice that this photo does not list (decision 30), as
    /// demosaic's other sensor's methods: only an edit from another photo holds one. Or,
    /// `control` a preset row's id, an option of a row whose photo lists options that this
    /// photo does not list (decision 27).
    #[error("{tool}.{control}: this photo does not list {option}")]
    NotListed {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        option: String,
    },
    #[error("{tool} has no preset row {preset}")]
    UnknownPreset {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        preset: String,
    },
    #[error("{tool}.{preset} has no option {option}")]
    UnknownOption {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        preset: Id,
        option: String,
    },
    #[error("{tool}.{preset}: this photo cannot have {option}")]
    Unavailable {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        preset: Id,
        option: String,
    },
    /// The tool's own fault, never the user's: its preset or its listing panicked for
    /// `option`, or it gave a value its control cannot take, wrote nothing, or wrote a
    /// control the row does not name.
    #[error("{tool}.{preset}: {option} failed: {message}")]
    PresetFailed {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        preset: Id,
        option: String,
        message: String,
    },
    /// A tool's colour picker's pick (decision 79) the tool got wrong: a write of a
    /// control the picker does not write, of a value its control cannot take, of a
    /// choice's option the photo does not list, or a pick that panicked. The tool's
    /// fault; nothing is written.
    #[error("{tool}'s picker {picker} failed: {message}")]
    PickFailed {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        picker: Id,
        message: String,
    },
    /// A coordinate's value, within its own range, that would put one of its view's
    /// controls outside its range.
    #[error("{tool}.{coordinate} refused: {source}")]
    Coordinate {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        coordinate: Id,
        source: ControlError,
    },
    /// The tool's own fault, never the user's: its view or its inverse panicked, gave no
    /// coordinates or not one for each, or gave no finite number for a control the view
    /// covers.
    #[error("{tool}.{view} failed: {message}")]
    ViewFailed {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        view: Id,
        message: String,
    },
    /// The tool's own fault, never the user's: its follow writes for `control` panicked,
    /// named a control it lacks or one the change set itself, or gave a value its control
    /// cannot take (decision 27).
    #[error("{tool}: following {control} failed: {message}")]
    FollowFailed {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
        message: String,
    },
    /// The tool's own fault, never the user's: a change moved the range of a control it
    /// wrote itself, the command's or a follow write's, leaving it outside (decision 30).
    #[error("{tool}: the change moved {control}'s range away from the value it wrote")]
    ClampFailed {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        control: Id,
    },
    #[error("no operation {0}")]
    UnknownOperation(String),
    #[error("{operation}: {source}")]
    Param {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        source: ParamError,
    },
    #[error("{operation}.{param} belongs to the tool {tool}, which sets it")]
    Owned {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        param: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
    },
    /// A parameter its tool owns with no control, holding it at the operation's value
    /// for the photo (`ProcessingTool::fixed`), as Raw black/white point holds the crop.
    #[error("{operation}.{param} is fixed by the tool {tool}")]
    Fixed {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        param: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
    },
    #[error("{operation} runs only while a tool sets it, so only tools set its parameters")]
    Optional {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
    },
    /// An instance past an operation's first (decision 140): a parameter no tool owns is
    /// of an operation an unedited photo runs, which has one instance, 0.
    #[error("{operation} has one instance an edit sets, 0, not {instance}")]
    Instance {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        instance: u32,
    },
    #[error("the tool {tool}: {source}")]
    Binding {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        tool: Id,
        source: ToolError,
    },
}

impl Edit {
    /// The edit of a photo with no edit, which `export` and `preview` render, and an
    /// export of a photo never edited (decision 142): nothing but Dynamic range's method,
    /// `method`, the Default tone mapper's, where it is not AgX, as a new photo's default
    /// steps fold to it ([`crate::history::Defaults`]).
    pub fn unedited(method: Method) -> Edit {
        let mut edit = Edit::default();
        let values = method.values();
        if !values.is_empty() {
            edit.tools.insert(DYNAMIC_RANGE.to_owned(), values);
        }
        edit
    }

    /// Nothing set and nothing marked: the photo as Apertrust first shows it.
    pub fn is_empty(&self) -> bool {
        self.tools.values().all(ToolValues::is_empty)
            && self.params.values().all(|p| p.iter().next().is_none())
    }

    /// Applies the tool `id` where the history leaves it not applied, as a change of it
    /// does (decision 78): an override `apertrust-cli` applies to a saved edit, as
    /// `export --set`, is such a change.
    pub fn apply(&mut self, id: &str) {
        self.unapplied.remove(id);
    }

    /// Whether the history leaves the tool `id` not applied (decision 78): no step up to
    /// its end holds it, of those darktable's workflow applies.
    pub fn unapplied(&self, id: &str) -> bool {
        self.unapplied.contains(id)
    }

    /// The values of the tool called `id`, if the edit touches it.
    pub fn tool(&self, id: &str) -> Option<&ToolValues> {
        self.tools.get(id)
    }

    /// Every tool the edit touches, by id.
    pub fn tools(&self) -> impl Iterator<Item = (&str, &ToolValues)> {
        self.tools.iter().map(|(id, values)| (id.as_str(), values))
    }

    /// The parameters the edit sets on the operation called `id`.
    pub fn params(&self, id: &str) -> Option<&ParamValues> {
        self.params.get(id)
    }

    /// Sets a control, refusing a value of another kind, a number outside the range the
    /// tool's values give it now (`ProcessingTool::range`, decision 30), the definition's
    /// where the tool's defaults for the photo panic, and a choice's option the photo,
    /// `image`, does not list (decision 30). Setting a control keeps it, so Auto and Match
    /// leave it alone, and turns a tool that is off on, whatever the value (decisions 32
    /// and 115).
    pub fn set_control(
        &mut self,
        tool: &dyn ProcessingTool,
        control: &str,
        value: ControlValue,
        image: &ImageContext,
        base: &Base,
    ) -> Result<(), EditError> {
        let (id, control) = find_control(tool, control)?;
        checked(tool, control, &value, image, base)?;
        // A tool's code may panic, as its binding is guarded against: the range is then
        // the definition's, which the check above holds the value to.
        let every = matches!(value, ControlValue::Number(_))
            .then(|| catch_unwind(AssertUnwindSafe(|| self.every(tool, image, base))).ok())
            .flatten();
        in_range(tool, control, &value, every.as_ref())?;
        let values = self.tools.entry(id.to_owned()).or_default();
        values.set(control.id, value);
        values.set_mark(control.id, Some(Mark::Kept));
        self.switch_on(tool);
        Ok(())
    }

    /// Sets several of a tool's controls as one change ([`Command::SetControls`]), each
    /// checked as [`Self::set_control`] checks it but a number's range, the one the tool's
    /// values give once every control is written, so the order they come in never matters.
    /// One refused refuses them all, and the edit is as it was. Each is kept, and a tool
    /// that is off is turned on.
    ///
    /// [`Command::SetControls`]: crate::session::Command::SetControls
    pub fn set_controls(
        &mut self,
        tool: &dyn ProcessingTool,
        values: &[(String, ControlValue)],
        image: &ImageContext,
        base: &Base,
    ) -> Result<(), EditError> {
        let before = self.clone();
        let result = self.write_controls(tool, values, image, base);
        if result.is_err() {
            *self = before;
        }
        result
    }

    /// [`Self::set_controls`]'s writes, then their ranges checked.
    fn write_controls(
        &mut self,
        tool: &dyn ProcessingTool,
        values: &[(String, ControlValue)],
        image: &ImageContext,
        base: &Base,
    ) -> Result<(), EditError> {
        let mut written = Vec::with_capacity(values.len());
        for (control, value) in values {
            let (id, control) = find_control(tool, control)?;
            checked(tool, control, value, image, base)?;
            let values = self.tools.entry(id.to_owned()).or_default();
            values.set(control.id, value.clone());
            values.set_mark(control.id, Some(Mark::Kept));
            written.push((control, value));
        }
        let every = catch_unwind(AssertUnwindSafe(|| self.every(tool, image, base))).ok();
        for (control, value) in written {
            in_range(tool, control, value, every.as_ref())?;
        }
        self.switch_on(tool);
        Ok(())
    }

    /// Turns a tool that is off on (decisions 32 and 115), as every write of one of its
    /// controls does: a switched tool, or one on by default turned off. An always-on tool
    /// stays as it is.
    fn switch_on(&mut self, tool: &dyn ProcessingTool) {
        let definition = tool.definition();
        if !definition.always_on {
            let id = definition.tool.id;
            let values = self.tools.entry(id.to_owned()).or_default();
            values.set_on(definition, true);
            self.tidy(id);
        }
    }

    /// Turns a tool on or off, keeping its values and marks (decision 115): on, it renders
    /// what it kept, darktable's defaults for every control it holds no value for; off, a
    /// switched tool renders nothing and one on by default leaves its operations out of
    /// the plan. A tool already so, as [`Self::is_on`] says, is left as it is, so off
    /// changes nothing on a tool the history leaves not applied; on, it applies it, a
    /// change of it as any other (decision 78). An always-on tool is refused.
    pub fn enable(&mut self, tool: &dyn ProcessingTool, on: bool) -> Result<(), EditError> {
        let definition = tool.definition();
        let id = definition.tool.id;
        if definition.always_on {
            return Err(EditError::AlwaysOn(id));
        }
        if self.is_on(tool) == on {
            return Ok(());
        }
        if on {
            self.apply(id);
        }
        let values = self.tools.entry(id.to_owned()).or_default();
        values.set_on(definition, on);
        self.tidy(id);
        Ok(())
    }

    /// Whether the tool renders (decision 115): a switched tool while it is on (decision
    /// 32); one on by default until it is turned off, but while the history's end lies
    /// before its default step (decision 78); an always-on tool always.
    pub fn is_on(&self, tool: &dyn ProcessingTool) -> bool {
        let definition = tool.definition();
        let id = definition.tool.id;
        let values = self.tools.get(id);
        if definition.switched {
            values.is_some_and(ToolValues::enabled)
        } else {
            values.is_none_or(|values| values.is_on(definition)) && !self.unapplied.contains(id)
        }
    }

    /// Takes a control back to its default for the photo, no longer kept. A tool on stays
    /// on, and one off stays off (decisions 32 and 115).
    pub fn reset_control(
        &mut self,
        tool: &dyn ProcessingTool,
        control: &str,
    ) -> Result<(), EditError> {
        let (id, control) = find_control(tool, control)?;
        if let Some(values) = self.tools.get_mut(id) {
            values.remove(control.id);
            values.set_mark(control.id, None);
        }
        self.tidy(id);
        Ok(())
    }

    /// Applies `option` of the tool's preset row `preset` on `image` (decision 2), one of
    /// the row's own or one the photo lists (decision 27): each control the option writes,
    /// some or all of the row's, takes its value for the photo and is kept, since choosing
    /// an option is the user's own action, and the tool's other controls stay as they are.
    /// An option the photo cannot have, or the row lacks, is refused, a listing row's
    /// [`EditError::NotListed`] for an id the photo does not list, and so is one whose tool
    /// fails, writing nothing, a control the row does not name or a value its control
    /// refuses, a choice's option the photo does not list (decision 30), or panicking:
    /// every value is checked before any is set, so a refused option changes nothing.
    /// Applied, it turns a tool that is off on (decisions 32 and 115). A row that declares it
    /// ([`PresetRow::follows`](apertrust_tools::PresetRow::follows)) then takes the tool's
    /// follow writes for each control whose value the option changed, in the same change,
    /// as after a control is set ([`Self::follow`]); one that fails refuses the option
    /// whole. An option that recalls the tool's memory is refused, as with no
    /// memory ([`Self::apply_preset_recalling`]).
    pub fn apply_preset(
        &mut self,
        tool: &dyn ProcessingTool,
        preset: &str,
        option: &str,
        image: &ImageContext,
        base: &Base,
    ) -> Result<(), EditError> {
        self.apply_preset_recalling(tool, preset, option, &Controls::new(), image, base)
            .map(drop)
    }

    /// [`Self::apply_preset`], an option whose values the tool's `memory` gives where
    /// [`ProcessingTool::preset`] gives none ([`ProcessingTool::recall`], decision 27), as
    /// White balance's user modified writes back the coefficients the session remembers.
    /// What its follow writes set to their fallback, as [`Self::follow`] says.
    pub fn apply_preset_recalling(
        &mut self,
        tool: &dyn ProcessingTool,
        preset: &str,
        option: &str,
        memory: &Controls,
        image: &ImageContext,
        base: &Base,
    ) -> Result<FellBack, EditError> {
        let definition = tool.definition();
        let id = definition.tool.id;
        let row = definition
            .preset(preset)
            .ok_or_else(|| EditError::UnknownPreset {
                tool: id,
                preset: preset.to_owned(),
            })?;
        let failed = |message: String| EditError::PresetFailed {
            tool: id,
            preset: row.id,
            option: option.to_owned(),
            message,
        };
        if !row.options.contains(&option) {
            if !row.listed {
                return Err(EditError::UnknownOption {
                    tool: id,
                    preset: row.id,
                    option: option.to_owned(),
                });
            }
            // A tool's code may panic, as its binding is guarded against: the option is
            // refused, never the photo.
            let listed = catch_unwind(AssertUnwindSafe(|| {
                tool.listed(row.id, &self.every(tool, image, base), image)
            }))
            .map_err(|panic| failed(panic_message(panic.as_ref())))?;
            if !listed.iter().any(|listed| listed.id == option) {
                return Err(EditError::NotListed {
                    tool: id,
                    control: row.id,
                    option: option.to_owned(),
                });
            }
        }
        let given = catch_unwind(AssertUnwindSafe(|| {
            (tool.preset(row.id, option, image))
                .or_else(|| tool.recall(row.id, option, memory, image))
        }))
        .map_err(|panic| failed(panic_message(panic.as_ref())))?
        .ok_or_else(|| EditError::Unavailable {
            tool: id,
            preset: row.id,
            option: option.to_owned(),
        })?;
        if given.is_empty() {
            return Err(failed("it writes nothing".to_owned()));
        }
        let mut checked = Vec::with_capacity(row.controls.len());
        for (control, value) in given.iter() {
            if !row.controls.contains(&control) {
                return Err(failed(format!(
                    "it writes {control}, which the row does not"
                )));
            }
            let (_, found) = find_control(tool, control)?;
            found
                .check(value)
                .map_err(|error| failed(error.to_string()))?;
            if let Some(unlisted) = unlisted(tool, found, value, image, base) {
                return Err(failed(format!(
                    "{control} {unlisted}, which this photo does not list"
                )));
            }
            checked.push((control, value.clone()));
        }
        let before = row.follows.then(|| self.clone());
        let written: Vec<&str> = checked.iter().map(|&(control, _)| control).collect();
        let values = self.tools.entry(id.to_owned()).or_default();
        for (control, value) in checked {
            values.set(control, value);
            values.set_mark(control, Some(Mark::Kept));
        }
        self.switch_on(tool);
        match before {
            Some(before) => self.follow(&before, tool, &written, image, base),
            None => Ok(FellBack::new()),
        }
    }

    /// Writes what the tool's colour picker `picker` picked (decision 79; `docs/pickers.md`,
    /// What a pick writes): each control of `writes` takes its value and is kept, with no
    /// follow writes, since a pick writes every control darktable's `color_picker_apply`
    /// keeps consistent. A value is stored as the tool's rule gave it, with one bound:
    /// a number past the range the tool's values give its control now, the
    /// parameter's hard limits, is held at the nearer limit, and a hue, a control in
    /// degrees over a whole turn, wrapped onto its turn instead, the same angle. A control
    /// the picker does not write, a value its control cannot take or a choice's option
    /// the photo does not list (decision 30) is the tool's failure, and nothing is
    /// written. It turns a tool that is off on (decisions 32 and 115).
    pub fn pick(
        &mut self,
        tool: &dyn ProcessingTool,
        picker: &Picker,
        writes: &Controls,
        image: &ImageContext,
        base: &Base,
    ) -> Result<(), EditError> {
        let id = tool.definition().tool.id;
        let failed = |message: String| EditError::PickFailed {
            tool: id,
            picker: picker.id,
            message,
        };
        let every = catch_unwind(AssertUnwindSafe(|| self.every(tool, image, base))).ok();
        let mut checked = Vec::new();
        for (control, value) in writes.iter() {
            if !picker.writes.contains(&control) {
                return Err(failed(format!("it writes {control}, which it may not")));
            }
            let (_, found) = find_control(tool, control)?;
            let value = match (value, found.kind) {
                (&ControlValue::Number(number), ControlKind::Number { min, max, .. }) => {
                    let (min, max) = every
                        .as_ref()
                        .and_then(|every| range_now(tool, control, every))
                        .map_or((min, max), |range| (range.min, range.max));
                    let turn = found.unit == Some(Unit::Degrees) && max - min == 360.0;
                    ControlValue::Number(if turn {
                        min + (number - min).rem_euclid(360.0)
                    } else {
                        number.clamp(min, max)
                    })
                }
                (value, _) => value.clone(),
            };
            found
                .check(&value)
                .map_err(|error| failed(error.to_string()))?;
            if let Some(unlisted) = unlisted(tool, found, &value, image, base) {
                return Err(failed(format!(
                    "{control} {unlisted}, which this photo does not list"
                )));
            }
            checked.push((control, value));
        }
        let values = self.tools.entry(id.to_owned()).or_default();
        for (control, value) in checked {
            values.set(control, value);
            values.set_mark(control, Some(Mark::Kept));
        }
        self.switch_on(tool);
        Ok(())
    }

    /// Turns a tool that is off on (decisions 32 and 115), as its picker turning on does,
    /// darktable turning the tool on with its picker; an always-on tool is always on.
    pub fn turn_on(&mut self, tool: &dyn ProcessingTool) {
        self.switch_on(tool);
    }

    /// What the edit holds of the tool `tool` alone: its values, if it has any, and
    /// whether the history leaves it not applied, for [`Self::put_back`].
    pub fn tool_state(&self, tool: &str) -> ToolState {
        ToolState {
            values: self.tools.get(tool).cloned(),
            unapplied: self.unapplied.contains(tool),
        }
    }

    /// Puts back the tool `tool` as `state` was, the rest of the edit as it is now.
    pub fn put_back(&mut self, tool: &str, state: ToolState) {
        match state.values {
            Some(values) => _ = self.tools.insert(tool.to_owned(), values),
            None => _ = self.tools.remove(tool),
        }
        if state.unapplied {
            self.unapplied.insert(tool.to_owned());
        } else {
            self.unapplied.remove(tool);
        }
    }

    /// Sets `coordinate`, a coordinate of one of the tool's lossless views, to `value`
    /// on `image` (decision 2), holding the view's other coordinates: those `held` keeps
    /// while the view's controls hold what it last wrote, else the tool's view of the
    /// edit's values. The view's controls take [`ProcessingTool::unview`]'s values, each
    /// kept, and `held` keeps the coordinates. A value outside the coordinate's range, or
    /// one that would put a control outside its own, is refused, and so is one whose tool
    /// fails: every value is checked before any is set, so a refused one changes nothing.
    /// Set to the value it has, it writes no value and keeps the controls, as setting a
    /// control keeps it, so the stored values move only when the view is edited. Either way
    /// it turns a tool that is off on, as setting a control does (decisions 32 and 115).
    pub fn set_coordinate(
        &mut self,
        held: &mut Held,
        tool: &dyn ProcessingTool,
        coordinate: &str,
        value: ControlValue,
        image: &ImageContext,
        base: &Base,
    ) -> Result<(), EditError> {
        let (id, view, at, found) = find_coordinate(tool, coordinate)?;
        let value = found
            .check(&value)
            .map_err(|source| EditError::Control { tool: id, source })?;
        let mut coordinates = self.coordinates(held, tool, view, image, base)?;
        if coordinates[at] == value {
            self.keep_coordinate(tool, found.id, true)?;
            self.switch_on(tool);
            return Ok(());
        }
        coordinates[at] = value;
        self.write_view(held, tool, view, coordinates, found.id, image)
    }

    /// Takes `coordinate` back to its value at the tool's defaults for the photo,
    /// holding the view's other coordinates, as [`Self::set_coordinate`] does. Once every
    /// coordinate of the view is at its defaults' value, the view's controls are reset
    /// exactly, values and marks, so an untouched tool stays untouched.
    pub fn reset_coordinate(
        &mut self,
        held: &mut Held,
        tool: &dyn ProcessingTool,
        coordinate: &str,
        image: &ImageContext,
        base: &Base,
    ) -> Result<(), EditError> {
        let (id, view, at, found) = find_coordinate(tool, coordinate)?;
        let defaults = default_coordinates(tool, view, image, base)?;
        let mut coordinates = self.coordinates(held, tool, view, image, base)?;
        let unchanged = coordinates[at] == defaults[at];
        coordinates[at] = defaults[at];
        if coordinates == defaults {
            if let Some(values) = self.tools.get_mut(id) {
                for control in view.controls {
                    values.remove(control);
                    values.set_mark(control, None);
                }
            }
            held.0.remove(&(id, view.id));
            self.tidy(id);
            return Ok(());
        }
        if unchanged {
            return Ok(());
        }
        // A reset leaves the tool on or off, as `reset_control` does (decisions 32 and
        // 115), though it writes the view's controls.
        let definition = tool.definition();
        let on = (self.tools.get(id)).map_or_else(
            || ToolValues::new().is_on(definition),
            |values| values.is_on(definition),
        );
        self.write_view(held, tool, view, coordinates, found.id, image)?;
        if let Some(values) = self.tools.get_mut(id) {
            values.set_on(definition, on);
        }
        self.tidy(id);
        Ok(())
    }

    /// Keeps or releases the controls of the view `coordinate` belongs to: a view's marks
    /// are its controls'.
    pub fn keep_coordinate(
        &mut self,
        tool: &dyn ProcessingTool,
        coordinate: &str,
        kept: bool,
    ) -> Result<(), EditError> {
        let (_, view, _, _) = find_coordinate(tool, coordinate)?;
        for control in view.controls {
            self.keep(tool, control, kept)?;
        }
        Ok(())
    }

    /// The coordinates of the tool's view `view` on `image`: those `held` keeps while
    /// the view's controls hold what it last wrote, else [`ProcessingTool::view`] of every
    /// control, the edit's value over its default for the photo.
    pub fn coordinates(
        &self,
        held: &Held,
        tool: &dyn ProcessingTool,
        view: &View,
        image: &ImageContext,
        base: &Base,
    ) -> Result<Vec<f32>, EditError> {
        let definition = tool.definition();
        if let Some(coordinates) = held.get(self, definition.tool.id, view) {
            return Ok(coordinates.to_vec());
        }
        viewed(tool, view, image, || self.every(tool, image, base))
    }

    /// Every control of the tool on `image`: the edit's value over its default for the
    /// photo.
    pub(crate) fn every(
        &self,
        tool: &dyn ProcessingTool,
        image: &ImageContext,
        base: &Base,
    ) -> Controls {
        let definition = tool.definition();
        let mut values = tool.defaults(image, base);
        if let Some(set) = self.tools.get(definition.tool.id) {
            for control in definition.controls {
                if let Some(value) = set.get(control.id) {
                    values.set(control.id, value.clone());
                }
            }
        }
        values
    }

    /// The tool's follow writes (decision 27; `docs/tools/README.md`, rule 13) for a
    /// change from `before` that set `set`, the controls a command wrote ([`written`]):
    /// for each of them whose value the change moved, in the definition's order, what
    /// [`ProcessingTool::follow`] gives on `image`, a later control's write over an earlier
    /// one's, each written and kept, as the command's own are, but a write of the control's
    /// default for the photo resets it, value and mark, as a reset does. A write that
    /// leaves a control as it is changes nothing. A write to a control the tool lacks or
    /// the change set, but the followed control's own declared rewrite
    /// ([`apertrust_tools::ProcessingDefinition::may_rewrite`], decision 126), of a value
    /// its control cannot take or a choice's option the photo does not list (decision 30),
    /// or a follow that panics is the tool's failure, [`EditError::FollowFailed`], and the
    /// edit is `before` again: a refused change changes nothing. Made, it gives the
    /// controls its writes set to their declared fallback ([`FellBack`]).
    pub fn follow(
        &mut self,
        before: &Edit,
        tool: &dyn ProcessingTool,
        set: &[&str],
        image: &ImageContext,
        base: &Base,
    ) -> Result<FellBack, EditError> {
        self.follow_as(before, tool, (set, Own::Refused), image, base)
    }

    /// [`Self::follow`] for several controls a change set together
    /// ([`Command::SetControls`]): a follow write to one of `set` is left out, the
    /// change's own value standing, as the tool worked them out together, but the
    /// followed control's declared fallback (decision 126).
    ///
    /// [`Command::SetControls`]: crate::session::Command::SetControls
    pub fn follow_together(
        &mut self,
        before: &Edit,
        tool: &dyn ProcessingTool,
        set: &[&str],
        image: &ImageContext,
        base: &Base,
    ) -> Result<FellBack, EditError> {
        self.follow_as(before, tool, (set, Own::Kept), image, base)
    }

    /// [`Self::follow`] or [`Self::follow_together`], by what a follow write to a control
    /// the change set is: `before` again where one fails.
    fn follow_as(
        &mut self,
        before: &Edit,
        tool: &dyn ProcessingTool,
        set: (&[&str], Own),
        image: &ImageContext,
        base: &Base,
    ) -> Result<FellBack, EditError> {
        let result = self.write_follows(before, tool, set, image, base);
        if result.is_err() {
            *self = before.clone();
        }
        result
    }

    /// [`Self::follow`]'s writes, every one checked before any is made.
    fn write_follows(
        &mut self,
        before: &Edit,
        tool: &dyn ProcessingTool,
        (set, own): (&[&str], Own),
        image: &ImageContext,
        base: &Base,
    ) -> Result<FellBack, EditError> {
        let definition = tool.definition();
        let id = definition.tool.id;
        let failed = |control: &'static str, message: String| EditError::FollowFailed {
            tool: id,
            control,
            message,
        };
        let by = definition
            .controls
            .iter()
            .find(|control| set.contains(&control.id))
            .map_or("defaults", |control| control.id);
        let (now, then) = catch_unwind(AssertUnwindSafe(|| {
            (
                self.every(tool, image, base),
                before.every(tool, image, base),
            )
        }))
        .map_err(|panic| failed(by, panic_message(panic.as_ref())))?;
        // Each write with the control whose follow wrote it.
        let mut writes: Vec<(&'static str, &'static Control, ControlValue)> = Vec::new();
        let moved = definition.controls.iter().filter(|control| {
            set.contains(&control.id) && now.get(control.id) != then.get(control.id)
        });
        for control in moved {
            let failed = |message: String| failed(control.id, message);
            // A tool's code may panic, as its binding is guarded against: the change is
            // refused, never the photo.
            let given = catch_unwind(AssertUnwindSafe(|| tool.follow(control.id, &now, image)))
                .map_err(|panic| failed(panic_message(panic.as_ref())))?;
            for (written, value) in given.iter() {
                // A rewrite of the followed control the definition declares (decision 126)
                // stands after a change of it alone, as darktable's failed automatic crop
                // sets its mode off and its crop writes back the margin the aspect moved;
                // after `SetControls` only a fallback does, the change's own values standing.
                let rewrite = written == control.id && definition.may_rewrite(written, value);
                let fallback = rewrite && definition.rewrite(written) != Rewrite::Any;
                if set.contains(&written) {
                    match own {
                        Own::Refused if rewrite => {}
                        Own::Kept if fallback => {}
                        Own::Kept => continue,
                        Own::Refused => {
                            return Err(failed(format!(
                                "rewrites {written}, which the change set"
                            )));
                        }
                    }
                }
                let found = definition
                    .control(written)
                    .ok_or_else(|| failed(format!("writes {written}, which it lacks")))?;
                found
                    .check(value)
                    .map_err(|error| failed(error.to_string()))?;
                writes.retain(|(_, other, _)| other.id != written);
                writes.push((control.id, found, value.clone()));
            }
        }
        writes.retain(|(_, control, value)| now.get(control.id) != Some(value));
        // Of the writes that change a control, one of an option the photo does not list
        // (decision 30); a write a later one replaces, or one of the value a control holds
        // already, from another photo's edit, changes nothing and fails nothing.
        for (by, control, value) in &writes {
            if let Some(unlisted) = unlisted(tool, control, value, image, base) {
                let written = control.id;
                return Err(failed(
                    by,
                    format!("writes {written} {unlisted}, which this photo does not list"),
                ));
            }
        }
        // A write that sets a control to its declared fallback, from another value: the
        // fallback taken, which its notice says (decision 126).
        let fell_back: FellBack = (writes.iter())
            .filter(|(_, control, value)| definition.fallback(control.id).as_ref() == Some(value))
            .map(|(_, control, _)| control.id)
            .collect();
        if writes.is_empty() {
            return Ok(fell_back);
        }
        // A write of a control's default for the photo resets it, value and mark, as a
        // command's own reset does, so a change and its reset leave the edit untouched.
        let defaults = tool.defaults(image, base);
        let values = self.tools.entry(id.to_owned()).or_default();
        for (_, control, value) in writes {
            let control = control.id;
            if defaults.get(control) == Some(&value) {
                values.remove(control);
                values.set_mark(control, None);
            } else {
                values.set(control, value);
                values.set_mark(control, Some(Mark::Kept));
            }
        }
        self.tidy(id);
        Ok(fell_back)
    }

    /// After a change from `before` on `image`, its own writes and its follow writes made,
    /// brings back inside its range every number a moved range left outside (decision 30;
    /// `docs/engine.md`, A range that follows other controls): for each of `tools`,
    /// [`check::clamp`]'s writes, each kept, as follow writes are, but a write of the
    /// control's default for the photo resets it, value and mark. A clamp of a control the
    /// change wrote itself, the command's or a follow write's, is the tool's failure,
    /// [`EditError::ClampFailed`], and the edit is `before` again: a refused change changes
    /// nothing. A tool whose defaults or ranges panic clamps nothing, its ranges being
    /// the definition's, which every value holds.
    pub fn clamp(
        &mut self,
        before: &Edit,
        tools: &[&dyn ProcessingTool],
        image: &ImageContext,
        base: &Base,
    ) -> Result<(), EditError> {
        for &tool in tools {
            let id = tool.definition().tool.id;
            // A tool's code may panic, as its binding is guarded against: that tool
            // clamps nothing, and the change goes on.
            let Ok((now, then, writes, defaults)) = catch_unwind(AssertUnwindSafe(|| {
                let now = self.every(tool, image, base);
                let writes = check::clamp(tool, &now);
                (
                    now,
                    before.every(tool, image, base),
                    writes,
                    tool.defaults(image, base),
                )
            })) else {
                continue;
            };
            if let Some((control, _)) = writes
                .iter()
                .find(|(control, _)| now.get(control) != then.get(control))
            {
                let error = EditError::ClampFailed { tool: id, control };
                *self = before.clone();
                return Err(error);
            }
            for (control, value) in writes.iter() {
                let values = self.tools.entry(id.to_owned()).or_default();
                if defaults.get(control) == Some(value) {
                    values.remove(control);
                    values.set_mark(control, None);
                } else {
                    values.set(control, value.clone());
                    values.set_mark(control, Some(Mark::Kept));
                }
            }
            self.tidy(id);
        }
        Ok(())
    }

    /// Brings a saved edit's numbers inside the ranges its tools' values give on `image`
    /// (decision 30), as a number outside its control's range is clamped as it is read
    /// (decision 21): each written at its range's nearer end, its mark as it was. Returns a
    /// warning for each, empty when every number holds; only a hand-written file holds one.
    /// A tool whose defaults or ranges panic is left as it is.
    pub fn clamp_read(
        &mut self,
        tools: &[&dyn ProcessingTool],
        image: &ImageContext,
        base: &Base,
    ) -> Vec<String> {
        let mut warnings = Vec::new();
        for &tool in tools {
            let id = tool.definition().tool.id;
            if !self.tools.contains_key(id) {
                continue;
            }
            // A tool's code may panic, as its binding is guarded against: that tool is
            // left as it is, and the photo opens.
            let Ok((now, writes, defaults)) = catch_unwind(AssertUnwindSafe(|| {
                let now = self.every(tool, image, base);
                let writes = check::clamp(tool, &now);
                (now, writes, tool.defaults(image, base))
            })) else {
                continue;
            };
            let values = self.tools.entry(id.to_owned()).or_default();
            for (control, value) in writes.iter() {
                let (Some(ControlValue::Number(was)), ControlValue::Number(is)) =
                    (now.get(control), value)
                else {
                    continue;
                };
                warnings.push(format!(
                    "{id}.{control} is {was}, outside the range its tool's values give; {is} instead"
                ));
                if defaults.get(control) == Some(value) {
                    values.remove(control);
                } else {
                    values.set(control, value.clone());
                }
            }
            self.tidy(id);
        }
        warnings
    }

    /// Writes what each tool's [`ProcessingTool::redrawn`] gives for its values on `image`, as
    /// darktable's `gui_update` writes some parameters as it redraws a module: White
    /// balance's `preset` from image area becomes what its coefficients match. Each value
    /// is written with its mark as it was, its default for the photo taken out of the
    /// edit, as a clamp of a read edit is ([`Self::clamp_read`]). The session calls it
    /// where darktable redraws, as a photo opens and after a move of the history's end:
    /// a change not yet a step. A tool whose code panics, or that gives a control it
    /// lacks or a value its control cannot take, is left as it is.
    pub fn redraw(&mut self, tools: &[&dyn ProcessingTool], image: &ImageContext, base: &Base) {
        for &tool in tools {
            let definition = tool.definition();
            let id = definition.tool.id;
            if !self.tools.contains_key(id) {
                continue;
            }
            // A tool's code may panic, as its binding is guarded against: that tool is
            // left as it is, and the photo opens.
            let Ok((writes, defaults)) = catch_unwind(AssertUnwindSafe(|| {
                let now = self.every(tool, image, base);
                (tool.redrawn(&now, image), tool.defaults(image, base))
            })) else {
                continue;
            };
            let holds = writes.iter().all(|(control, value)| {
                (definition.control(control)).is_some_and(|found| found.check(value).is_ok())
            });
            if !holds {
                continue;
            }
            let values = self.tools.entry(id.to_owned()).or_default();
            for (control, value) in writes.iter() {
                if defaults.get(control) == Some(value) {
                    values.remove(control);
                } else {
                    values.set(control, value.clone());
                }
            }
            self.tidy(id);
        }
    }

    /// Writes `coordinates` into the view's controls through [`ProcessingTool::unview`],
    /// each kept, once every value is checked, and holds them; `coordinate` is the one set.
    fn write_view(
        &mut self,
        held: &mut Held,
        tool: &dyn ProcessingTool,
        view: &'static View,
        coordinates: Vec<f32>,
        coordinate: &'static str,
        image: &ImageContext,
    ) -> Result<(), EditError> {
        let id = tool.definition().tool.id;
        let failed = |message: String| EditError::ViewFailed {
            tool: id,
            view: view.id,
            message,
        };
        // A tool's code may panic, as its binding is guarded against: the value is
        // refused, never the photo.
        let given = catch_unwind(AssertUnwindSafe(|| {
            tool.unview(view.id, &coordinates, image)
        }))
        .map_err(|panic| failed(panic_message(panic.as_ref())))?
        .ok_or_else(|| failed("no values".to_owned()))?;
        let mut wrote = Vec::with_capacity(view.controls.len());
        for &control in view.controls {
            let value = match given.get(control) {
                // Infinite or NaN is the tool's fault, never the coordinate's.
                Some(ControlValue::Number(v)) if v.is_finite() => ControlValue::Number(*v),
                _ => return Err(failed(format!("no finite number for {control}"))),
            };
            let (_, found) = find_control(tool, control)?;
            found
                .check(&value)
                .map_err(|source| EditError::Coordinate {
                    tool: id,
                    coordinate,
                    source,
                })?;
            wrote.push(value);
        }
        let values = self.tools.entry(id.to_owned()).or_default();
        for (control, value) in view.controls.iter().zip(&wrote) {
            values.set(control, value.clone());
            values.set_mark(control, Some(Mark::Kept));
        }
        self.switch_on(tool);
        held.0.insert(
            (id, view.id),
            Hold {
                controls: view.controls,
                wrote,
                coordinates,
            },
        );
        Ok(())
    }

    /// Takes every control of the tool back to its default, with no marks, and turns a
    /// switched tool off (decision 32) and one on by default on, as darktable's reset
    /// does (decision 115), but for the controls the tool's reset keeps, unmarked, as
    /// Dynamic range's method (`ProcessingTool::reset_keeps`, decision 142).
    pub fn reset_tool(&mut self, tool: &dyn ProcessingTool) {
        let id = tool.definition().tool.id;
        let Some(reset) = self.tools.remove(id) else {
            return;
        };
        let mut kept = ToolValues::new();
        for &control in tool.reset_keeps() {
            if let Some(value) = reset.get(control) {
                kept.set(control, value.clone());
            }
        }
        if !kept.is_empty() {
            self.tools.insert(id.to_owned(), kept);
        }
    }

    /// Makes the tool's values exactly `values` on `image`, as a preset or a style sets
    /// them (decision 106): each control `values` holds takes its value and its mark, every
    /// other goes back to its default, unmarked. A tool that is not always on is on or off
    /// as `values` says ([`ToolValues::is_on`]), off holding its values and marks
    /// (decisions 32 and 115); an always-on tool stays on.
    ///
    /// A control the tool lacks is refused, and so are a value of another kind, one a
    /// control not ported cannot take and a choice's option the photo does not list
    /// (decision 30), as [`Self::set_control`] refuses them, every value checked before
    /// any is set. A number outside its control's range, or the range the values give, is
    /// brought inside, as a saved edit's is as it is read ([`Self::clamp_read`]): the
    /// values may come from another photo. Returns a warning for each number the range the
    /// values give moved; one past its control's own range is moved without one. From a
    /// file's entry, [`crate::sidecar::tool_values`] has clamped an older version's migrated
    /// values already, warning of each, and parked a current version's entry holding a value
    /// out of range.
    pub fn set_tool(
        &mut self,
        tool: &dyn ProcessingTool,
        values: &ToolValues,
        image: &ImageContext,
        base: &Base,
    ) -> Result<Vec<String>, EditError> {
        let definition = tool.definition();
        let id = definition.tool.id;
        let on = values.is_on(definition);
        let mut set = ToolValues::new();
        for (name, value) in values.values() {
            let (_, control) = find_control(tool, name)?;
            let value = (control.clamp(value.clone()))
                .map_err(|source| EditError::Control { tool: id, source })?;
            if let Some(option) = unlisted(tool, control, &value, image, base) {
                return Err(EditError::NotListed {
                    tool: id,
                    control: control.id,
                    option: option.to_owned(),
                });
            }
            set.set(control.id, value);
        }
        for (name, mark) in values.marks() {
            let (_, control) = find_control(tool, name)?;
            set.set_mark(control.id, Some(mark));
        }
        set.set_on(definition, on);
        self.tools.insert(id.to_owned(), set);
        self.tidy(id);
        Ok(self.clamp_read(&[tool], image, base))
    }

    /// Keeps a control or releases it. Keeping an untouched control holds it at its
    /// default; releasing a set one leaves its value, free for Auto and Match. It never
    /// turns a tool on, nor off (decisions 32 and 115).
    pub fn keep(
        &mut self,
        tool: &dyn ProcessingTool,
        control: &str,
        kept: bool,
    ) -> Result<(), EditError> {
        let (id, control) = find_control(tool, control)?;
        let values = self.tools.entry(id.to_owned()).or_default();
        values.set_mark(control.id, kept.then_some(Mark::Kept));
        self.tidy(id);
        Ok(())
    }

    /// Sets a parameter no tool owns, of an operation an unedited photo runs, refusing
    /// a value out of its range ([`unowned`]) and any instance but 0, the one such an
    /// operation has (decision 140).
    pub fn set_param(
        &mut self,
        operations: &[&dyn Operation],
        tools: &[&dyn ProcessingTool],
        (operation, instance): (&str, u32),
        param: &str,
        value: Value,
    ) -> Result<(), EditError> {
        let (operation, param) = unowned(operations, tools, operation, param)?;
        if instance != 0 {
            return Err(EditError::Instance {
                operation,
                instance,
            });
        }
        param
            .check(&value)
            .map_err(|source| EditError::Param { operation, source })?;
        self.params
            .entry(operation.to_owned())
            .or_default()
            .set(param.name, value);
        Ok(())
    }

    /// Takes a parameter [`Self::set_param`] could set back to its default.
    pub fn reset_param(
        &mut self,
        operations: &[&dyn Operation],
        tools: &[&dyn ProcessingTool],
        operation: &str,
        param: &str,
    ) -> Result<(), EditError> {
        let (operation, param) = unowned(operations, tools, operation, param)?;
        if let Some(params) = self.params.get_mut(operation) {
            params.remove(param.name);
            if params.iter().next().is_none() {
                self.params.remove(operation);
            }
        }
        Ok(())
    }

    /// Forgets a tool the edit no longer touches.
    fn tidy(&mut self, tool: &str) {
        if self.tools.get(tool).is_some_and(ToolValues::is_empty) {
            self.tools.remove(tool);
        }
    }
}

/// The tool called `id`.
pub fn tool<'m>(
    tools: &[&'m dyn ProcessingTool],
    id: &str,
) -> Result<&'m dyn ProcessingTool, EditError> {
    tools
        .iter()
        .copied()
        .find(|tool| tool.definition().tool.id == id)
        .ok_or_else(|| EditError::UnknownTool(id.to_owned()))
}

/// The controls a command on `control`, one of the tool's controls or a coordinate of one
/// of its views, writes: the control, or the view's controls; none for an id the tool
/// lacks, which the command refuses.
pub fn written(tool: &dyn ProcessingTool, control: &str) -> &'static [&'static str] {
    let definition = tool.definition();
    match (definition.coordinate(control), definition.control(control)) {
        (Some((view, _)), _) => view.controls,
        (None, Some(found)) => std::slice::from_ref(&found.id),
        (None, None) => &[],
    }
}

/// The options the choice `control` lists on `image` (decision 30):
/// [`ProcessingTool::options`], or every option where the tool's code panics or gives a
/// list that does not hold together ([`check::listed`]), with why. A control that is no
/// choice lists none. The edit refuses any other option, and the session reports the list,
/// warning once of a failure, so both read it alike.
pub fn listed(
    tool: &dyn ProcessingTool,
    control: &Control,
    image: &ImageContext,
    base: &Base,
) -> (Vec<&'static str>, Option<String>) {
    let ControlKind::Choice { options, .. } = control.kind else {
        return (Vec::new(), None);
    };
    // A tool's code may panic, as its binding is guarded against: the photo lists every
    // option, never none.
    let given = catch_unwind(AssertUnwindSafe(|| {
        let listed = tool.options(control.id, image);
        let default = tool.defaults(image, base).get(control.id).cloned();
        (listed, default.unwrap_or_else(|| control.default()))
    }));
    match given {
        Ok((listed, default)) => match check::listed(control, &listed, &default) {
            None => (listed, None),
            problem => (options.to_vec(), problem),
        },
        Err(panic) => (options.to_vec(), Some(panic_message(panic.as_ref()))),
    }
}

/// What the photo shows of one control's row (decision 88): whether it shows at all
/// ([`ProcessingTool::visible`]) and a value of the photo's after its label
/// ([`ProcessingTool::label_value`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoRow {
    pub visible: bool,
    pub label_value: Option<LabelValue>,
}

impl Default for PhotoRow {
    /// Shown, with no value: what a tool that overrides neither gives.
    fn default() -> Self {
        Self {
            visible: true,
            label_value: None,
        }
    }
}

/// What `image` shows of each of the tool's controls' rows, in the definition's order
/// (decision 88): every row shown with no value where the tool's code panics, with why,
/// and a value that is not finite left out. Both read the photo alone, so the session
/// asks as the photo opens and again where its decode's context replaces the metadata's.
pub fn photo_rows(
    tool: &dyn ProcessingTool,
    image: &ImageContext,
) -> (Vec<PhotoRow>, Option<String>) {
    let controls = tool.definition().controls;
    // A tool's code may panic, as its binding is guarded against: every row shows, as
    // before the redesign.
    let given = catch_unwind(AssertUnwindSafe(|| {
        controls
            .iter()
            .map(|control| PhotoRow {
                visible: tool.visible(control.id, image),
                label_value: tool
                    .label_value(control.id, image)
                    .filter(|label| label.value.is_finite()),
            })
            .collect()
    }));
    match given {
        Ok(rows) => (rows, None),
        Err(panic) => (
            vec![PhotoRow::default(); controls.len()],
            Some(panic_message(panic.as_ref())),
        ),
    }
}

/// The range of the number control `control` while the tool's controls hold `values`
/// (decision 30), with why it is the definition's, where the tool's code panics or
/// gives one that does not hold ([`check::range`]). `None` for a control that is no
/// number. The edit refuses a value outside it and the session reports it, warning once of
/// a failure, so both read it alike.
pub fn range(
    tool: &dyn ProcessingTool,
    control: &str,
    values: &Controls,
) -> Option<(Range, Option<String>)> {
    let definition = tool.definition().range(control)?;
    // A tool's code may panic, as its binding is guarded against: the range is the
    // definition's, which every value it may hold lies in.
    Some(
        match catch_unwind(AssertUnwindSafe(|| check::range(tool, control, values))) {
            Ok(Some(Ok(range))) => (range, None),
            Ok(_) => (definition, Some("its range does not hold".to_owned())),
            Err(panic) => (definition, Some(panic_message(panic.as_ref()))),
        },
    )
}

/// [`range`]'s range alone.
fn range_now(tool: &dyn ProcessingTool, control: &str, values: &Controls) -> Option<Range> {
    range(tool, control, values).map(|(range, _)| range)
}

/// Refuses `value` for `control` of `tool` where its kind is another, or it is a choice's
/// option the photo, `image`, does not list (decision 30).
fn checked(
    tool: &dyn ProcessingTool,
    control: &'static Control,
    value: &ControlValue,
    image: &ImageContext,
    base: &Base,
) -> Result<(), EditError> {
    let id = tool.definition().tool.id;
    control
        .check(value)
        .map_err(|source| EditError::Control { tool: id, source })?;
    match unlisted(tool, control, value, image, base) {
        Some(option) => Err(EditError::NotListed {
            tool: id,
            control: control.id,
            option: option.to_owned(),
        }),
        None => Ok(()),
    }
}

/// Refuses a number outside the range the tool's values, `every`, give `control`
/// (`ProcessingTool::range`, decision 30); with no values, where the tool's code panicked,
/// the definition's, which [`checked`] holds it to.
fn in_range(
    tool: &dyn ProcessingTool,
    control: &'static Control,
    value: &ControlValue,
    every: Option<&Controls>,
) -> Result<(), EditError> {
    if let ControlValue::Number(number) = *value
        && let Some(range) = every.and_then(|every| range_now(tool, control.id, every))
        && !range.contains(number)
    {
        let source = ControlError::OutOfRange {
            control: control.id,
            value: f64::from(number),
            min: f64::from(range.min),
            max: f64::from(range.max),
        };
        return Err(EditError::Control {
            tool: tool.definition().tool.id,
            source,
        });
    }
    Ok(())
}

/// The option `value` holds, where `control` is a choice that `image` does not list it
/// for.
fn unlisted(
    tool: &dyn ProcessingTool,
    control: &Control,
    value: &ControlValue,
    image: &ImageContext,
    base: &Base,
) -> Option<&'static str> {
    let (ControlKind::Choice { options, .. }, ControlValue::Choice(i)) = (control.kind, value)
    else {
        return None;
    };
    let option = options.get(*i as usize).copied()?;
    let (listed, _) = listed(tool, control, image, base);
    (!listed.contains(&option)).then_some(option)
}

/// The controls a change's follow writes set to their declared fallback from another
/// value (decision 126; [`apertrust_tools::Rewrite::Fallback`]), in the order written,
/// each said once by its notice ([`apertrust_tools::messages::fallback`]), as Rotate and
/// perspective's failed fit sets Automatic cropping off: none where nothing fell back.
pub type FellBack = Vec<&'static str>;

/// What a follow write to a control the change set is ([`Edit::follow`]): the tool's
/// failure after one control set, left out after several set together.
#[derive(Clone, Copy)]
enum Own {
    Refused,
    Kept,
}

fn find_control(
    tool: &dyn ProcessingTool,
    control: &str,
) -> Result<(&'static str, &'static Control), EditError> {
    let definition = tool.definition();
    let found = definition
        .control(control)
        .ok_or_else(|| EditError::UnknownControl {
            tool: definition.tool.id,
            control: control.to_owned(),
        })?;
    Ok((definition.tool.id, found))
}

/// The coordinate called `coordinate` of one of the tool's views: the tool's id, the
/// view, the coordinate's place in it, and the coordinate.
fn find_coordinate(
    tool: &dyn ProcessingTool,
    coordinate: &str,
) -> Result<(&'static str, &'static View, usize, &'static Coordinate), EditError> {
    let definition = tool.definition();
    let (view, at) =
        definition
            .coordinate(coordinate)
            .ok_or_else(|| EditError::UnknownControl {
                tool: definition.tool.id,
                control: coordinate.to_owned(),
            })?;
    Ok((definition.tool.id, view, at, &view.coordinates[at]))
}

/// The coordinates of the tool's view `view` at its defaults for `image`: what a
/// coordinate's reset takes it back to.
pub fn default_coordinates(
    tool: &dyn ProcessingTool,
    view: &View,
    image: &ImageContext,
    base: &Base,
) -> Result<Vec<f32>, EditError> {
    viewed(tool, view, image, || tool.defaults(image, base))
}

/// [`ProcessingTool::view`] of the values `values` gives, one coordinate for each of the
/// view's; the tool's failure, a panic included, an error.
fn viewed(
    tool: &dyn ProcessingTool,
    view: &View,
    image: &ImageContext,
    values: impl FnOnce() -> Controls,
) -> Result<Vec<f32>, EditError> {
    let failed = |message: String| EditError::ViewFailed {
        tool: tool.definition().tool.id,
        view: view.id,
        message,
    };
    let coordinates = catch_unwind(AssertUnwindSafe(|| tool.view(view.id, &values(), image)))
        .map_err(|panic| failed(panic_message(panic.as_ref())))?
        .ok_or_else(|| failed("no coordinates".to_owned()))?;
    if coordinates.len() != view.coordinates.len() {
        let (given, wanted) = (coordinates.len(), view.coordinates.len());
        return Err(failed(format!("{given} coordinates for {wanted}")));
    }
    Ok(coordinates)
}

/// The coordinates a session holds through gestures on lossless views, by tool and view
/// (decision 2; `docs/engine.md`, Preset rows and lossless views). A view's are taken when
/// a gesture on one of its coordinates begins, from the tool's view of the stored
/// values, and last while the view's controls hold exactly what was last written through
/// it, so dragging one coordinate leaves the others exactly where they were however many
/// steps the drag takes. Any change that leaves those controls holding other values drops
/// them, and the next edit starts from the stored values again; a view reads only its own
/// controls ([`ProcessingTool::view`]), so no other change can move them. Nothing of it is
/// saved.
#[derive(Debug, Clone, Default)]
pub struct Held(BTreeMap<(&'static str, &'static str), Hold>);

#[derive(Debug, Clone)]
struct Hold {
    /// The view's controls, and the values last written into them, in its order.
    controls: &'static [&'static str],
    wrote: Vec<ControlValue>,
    coordinates: Vec<f32>,
}

impl Held {
    /// The tool's view's held coordinates, while its controls hold what was written.
    fn get(&self, edit: &Edit, tool: &'static str, view: &View) -> Option<&[f32]> {
        let hold = self.0.get(&(tool, view.id))?;
        hold.holds(edit, tool).then_some(&hold.coordinates[..])
    }

    /// Drops the coordinates of every view whose controls no longer hold what was last
    /// written through it: after any change but through the view, its gesture is over.
    pub fn prune(&mut self, edit: &Edit) {
        self.0.retain(|&(tool, _), hold| hold.holds(edit, tool));
    }
}

impl Hold {
    fn holds(&self, edit: &Edit, tool: &str) -> bool {
        let values = edit.tools.get(tool);
        self.controls
            .iter()
            .zip(&self.wrote)
            .all(|(control, wrote)| values.and_then(|v| v.get(control)) == Some(wrote))
    }
}

/// `operation.param`, if an edit may set it at operation level: a parameter no tool
/// owns, of an operation an unedited photo runs. Any other is refused, so a saved value
/// can never wait unseen on an optional operation and appear once a tool adds it.
pub fn unowned(
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    operation: &str,
    param: &str,
) -> Result<(&'static str, &'static Param), EditError> {
    let found = operations
        .iter()
        .find(|candidate| candidate.manifest().id == operation)
        .ok_or_else(|| EditError::UnknownOperation(operation.to_owned()))?;
    let manifest = found.manifest();
    let param = found
        .schema()
        .param(param)
        .ok_or_else(|| EditError::Param {
            operation: manifest.id,
            source: ParamError::Unknown(param.to_owned()),
        })?;
    if !manifest.default_enabled {
        return Err(EditError::Optional {
            operation: manifest.id,
        });
    }
    if let Some(owner) = check::owner(tools, manifest.id, param.name, 0) {
        let (operation, param, tool) = (manifest.id, param.name, owner.definition().tool.id);
        let fixed = owner
            .fixed()
            .iter()
            .any(|fixed| fixed.operation == operation && fixed.param == param);
        return Err(if fixed {
            EditError::Fixed {
                operation,
                param,
                tool,
            }
        } else {
            EditError::Owned {
                operation,
                param,
                tool,
            }
        });
    }
    Ok((manifest.id, param))
}

/// What a panic carried, as text.
pub(crate) fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default()
}

/// The instances an edit renders, and the tools left out of them.
pub struct Bound<'a> {
    pub instances: Vec<Instance<'a>>,
    /// Each tool whose binding set a parameter it does not own or a value its schema
    /// refuses, or panicked: none of its settings are in `instances`.
    pub failed: Vec<(&'static str, ToolError)>,
    /// The id of every operation, in the order they run for the edit, each at the slot it
    /// runs at, its second where its tool places it there (decision 151), planned or not:
    /// where a picker or a readout of an operation none of whose instances runs reads
    /// (`session::pickers::place`), as Levels' at its defaults (decision 150).
    pub order: Vec<&'static str>,
}

impl<'a> Bound<'a> {
    /// The instances, or the first tool that failed: for an export, which renders the
    /// edit as it is or not at all.
    pub fn all(self) -> Result<Vec<Instance<'a>>, EditError> {
        match self.failed.into_iter().next() {
            Some((tool, source)) => Err(EditError::Binding { tool, source }),
            None => Ok(self.instances),
        }
    }
}

/// The operations `tool` chooses to run for its values in `edit`, while it is on, where it
/// chooses (`ProcessingTool::runs`, decision 142).
fn chosen(tool: &dyn ProcessingTool, edit: &Edit) -> Option<&'static [&'static str]> {
    if !edit.is_on(tool) {
        return None;
    }
    let id = tool.definition().tool.id;
    let values = edit.tools.get(id).cloned().unwrap_or_default();
    tool.runs(&values)
}

/// Whether `tool` places every instance of its operations at their second slot for its
/// values in `edit` (`ProcessingTool::second_slot`, decision 151), on or off: an
/// operation of a tool that is off is not planned, wherever it would run.
fn second_slot(tool: &dyn ProcessingTool, edit: &Edit) -> bool {
    let values = edit.tools.get(tool.definition().tool.id);
    values.is_some_and(|values| tool.second_slot(values))
}

/// One tool's settings for `values`, each checked: what it may set, or why not. A tool
/// off is never bound (decision 115); a switched one on is bound with its values off its
/// defaults, possibly none (decision 32).
fn bind(
    tool: &dyn ProcessingTool,
    edit: &Edit,
    operations: &[&dyn Operation],
    image: &ImageContext,
    base: &Base,
) -> Result<Vec<apertrust_tools::Setting>, ToolError> {
    let Some(values) = edit.tools.get(tool.definition().tool.id) else {
        return Ok(Vec::new());
    };
    let definition = tool.definition();
    let switched = definition.switched;
    if !values.is_on(definition) {
        return Ok(Vec::new());
    }
    // A tool's code may panic, as `Base::float` does on a parameter it lacks: that
    // tool is left out, never the photo.
    let settings = catch_unwind(AssertUnwindSafe(|| {
        let values = values.off_defaults(&tool.defaults(image, base));
        if values.is_empty() && !switched {
            return Vec::new();
        }
        tool.bind(&values, image, base)
    }))
    .map_err(|panic| ToolError::Panicked(panic_message(panic.as_ref())))?;
    for setting in &settings {
        check::setting(tool, operations, setting)?;
    }
    Ok(settings)
}

/// The instances `edit` renders on `image` (decision 28): every operation an unedited
/// photo runs, with the edit's parameters no tool owns, and every other operation only
/// while a binding sets one of its parameters or a switched tool owning one of them is
/// on (decision 32), but for one that runs none at its defaults, as Levels (decision
/// 150, `ProcessingTool::planned_while_on`), each with what the bindings set, in the
/// order of `operations`, but for one moved to its second slot (below). A tool is bound
/// only with its controls off their defaults for the photo, and not at all when it has none, but a switched tool on, bound with none,
/// so its operations run at their own defaults; a tool off is never bound. A tool on by default that is off,
/// turned off or left not applied by the history (decisions 78 and 115), leaves out each
/// operation it owns a parameter of, as darktable's pipe skips a module off. So an empty
/// edit, or one whose tools are all at their defaults, the switched ones off, gives
/// exactly the default pipeline.
/// An operation's instance past 0 (decision 140) is planned only while a binding sets one
/// of its parameters, never for a switched tool's being on, which a tool's binding does
/// only while that instance's values are off their defaults; it runs after the
/// operation's earlier instances, in their numbers' order.
/// A tool that chooses which of its operations run (`ProcessingTool::runs`), as Dynamic
/// range runs its chosen method's alone (decision 142), plans each it chooses while it
/// is on, at its defaults where its binding sets nothing, and leaves out every other
/// operation it owns, as for a tool turned off.
/// A tool that places its operations at their second slot (`ProcessingTool::second_slot`),
/// as Curves' Works on Final tones does (decision 151), moves every instance of each it
/// owns there, together, where its manifest declares one; the instances come in the order
/// they run, so one moved comes after the tone mappers.
/// A tool whose binding
/// sets a parameter it does not own or a value its schema refuses, or panics, is left
/// out whole and reported in [`Bound::failed`]; the others still render.
pub fn instances<'a>(
    edit: &Edit,
    operations: &[&'a dyn Operation],
    tools: &[&dyn ProcessingTool],
    image: &ImageContext,
) -> Bound<'a> {
    instances_over(
        edit,
        operations,
        tools,
        image,
        &Base::new(operations, image),
    )
}

/// [`instances`] over `base`, the operations' defaults for `image`, which the caller holds:
/// the session builds it once a photo (decision 173), so an operation's search of a
/// database for its defaults runs once, not at every plan.
pub fn instances_over<'a>(
    edit: &Edit,
    operations: &[&'a dyn Operation],
    tools: &[&dyn ProcessingTool],
    image: &ImageContext,
    base: &Base,
) -> Bound<'a> {
    // By operation and instance number, each operation's instances in their numbers' order.
    let mut bound: BTreeMap<(&'static str, u32), ParamValues> = BTreeMap::new();
    let mut failed = Vec::new();
    for &tool in tools {
        match bind(tool, edit, operations, image, base) {
            Ok(settings) => {
                // A switched tool on plans each operation it owns a parameter of, its
                // first instance, but one that runs none at its defaults (decision 150).
                if tool.definition().switched && edit.is_on(tool) && tool.planned_while_on() {
                    for owned in tool.owns().iter().filter(|owned| owned.instance == 0) {
                        bound.entry((owned.operation, 0)).or_default();
                    }
                }
                // A tool choosing its operations plans each it chooses (decision 142).
                if let Some(runs) = chosen(tool, edit) {
                    for &operation in runs {
                        bound.entry((operation, 0)).or_default();
                    }
                }
                for setting in settings {
                    bound
                        .entry((setting.operation, setting.instance))
                        .or_default()
                        .set(setting.param, setting.value);
                }
            }
            Err(error) => failed.push((tool.definition().tool.id, error)),
        }
    }
    // A tool on by default that is off, or not applied, leaves out each operation it owns
    // a parameter of (decisions 78 and 115).
    let mut skipped: BTreeSet<&str> = BTreeSet::new();
    // Each operation whose tool places it at its second slot (decision 151).
    let mut moved: BTreeSet<&str> = BTreeSet::new();
    for &tool in tools {
        if second_slot(tool, edit) {
            moved.extend(tool.owns().iter().map(|owned| owned.operation));
        }
        if tool.definition().on_by_default() && !edit.is_on(tool) {
            skipped.extend(tool.owns().iter().map(|owned| owned.operation));
        }
        // And one choosing its operations each it does not choose (decision 142).
        if let Some(runs) = chosen(tool, edit) {
            let others = tool.owns().iter().map(|owned| owned.operation);
            skipped.extend(others.filter(|operation| !runs.contains(operation)));
        }
    }
    let mut instances = Vec::new();
    for &operation in operations {
        let manifest = operation.manifest();
        if skipped.contains(manifest.id) {
            continue;
        }
        let second_slot = manifest.second_slot.is_some() && moved.contains(manifest.id);
        let set = bound.remove(&(manifest.id, 0));
        if manifest.default_enabled || set.is_some() {
            let mut params = match edit.params.get(manifest.id) {
                Some(params) if manifest.default_enabled => params.clone(),
                _ => ParamValues::new(),
            };
            for (name, value) in set.iter().flat_map(ParamValues::iter) {
                params.set(name, value.clone());
            }
            instances.push(Instance {
                operation,
                params,
                number: 0,
                second_slot,
            });
        }
        let later = bound.range((manifest.id, 1)..=(manifest.id, u32::MAX));
        instances.extend(later.map(|(&(_, number), params)| Instance {
            operation,
            params: params.clone(),
            number,
            second_slot,
        }));
    }
    // In pipeline order, as `operations` are, an operation at its second slot among those
    // after the tone mappers; a stable sort keeps one operation's instances in their order.
    instances.sort_by(|a, b| a.slot().pipeline_order(&b.slot()));
    let slot = |operation: &&dyn Operation| {
        let manifest = operation.manifest();
        manifest.slot_at(moved.contains(manifest.id))
    };
    let mut order: Vec<&dyn Operation> = operations.to_vec();
    order.sort_by(|a, b| slot(a).pipeline_order(&slot(b)));
    let order = order
        .iter()
        .map(|operation| operation.manifest().id)
        .collect();
    Bound {
        instances,
        failed,
        order,
    }
}

#[cfg(test)]
mod tests;
