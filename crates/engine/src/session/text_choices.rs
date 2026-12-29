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

//! The names a text control chooses from, on request (decision 171): a tool's text
//! control maps one text parameter as it is (`Map::Same`, which the tools' check holds),
//! and its operation lists the names for it ([`Operation::text_choices`]), answered by
//! [`Event::TextChoices`]. A `SetControl` of such a control writes what its operation
//! gives for the name chosen ([`Operation::text_chosen`]), each parameter as the control
//! that owns it in the tool's mapping table, in the same change: one step of the history.

use apertrust_plugin::{ImageContext, Operation, ParamValues};
use apertrust_tools::mapping::{self, Mapping, Params};
use apertrust_tools::{Base, ControlKind, ControlValue, ProcessingDefinition, ProcessingTool};

use super::{Engine, Event, SessionError};
use crate::edit::{self, Edit, EditError};

impl Engine {
    /// [`super::Command::TextChoices`]: what `tool`'s text control `control` chooses from
    /// at the open photo's edit, `typed` the name typed so far, as the event answering the
    /// command. Refused for a tool or a control the tool lacks, for a control with no
    /// choices, and with no photo open.
    pub(super) fn text_choices(
        &self,
        tool: &str,
        control: &str,
        typed: Option<&str>,
    ) -> Result<Event, SessionError> {
        let processing = edit::tool(&self.tools, tool)?;
        let definition = processing.definition();
        if definition.control(control).is_none() {
            return Err(EditError::UnknownControl {
                tool: definition.tool.id,
                control: control.to_owned(),
            }
            .into());
        }
        let no_choices = || SessionError::NoTextChoices {
            tool: tool.to_owned(),
            control: control.to_owned(),
        };
        let row = text_row(definition, control).ok_or_else(no_choices)?;
        let open = self.open.as_ref().ok_or(SessionError::NoPhoto)?;
        let (operation, params) = params(
            &open.edit,
            &self.tools,
            self.operations,
            (&open.image, &open.base),
            row,
        )
        .ok_or_else(no_choices)?;
        let choices = operation
            .text_choices(row.param.param, &params, &open.image, typed)
            .transpose()
            .ok_or_else(no_choices)?;
        Ok(Event::TextChoices {
            command: self.applied,
            tool: tool.to_owned(),
            control: control.to_owned(),
            choices,
        })
    }
}

/// The row of `definition`'s mapping table that binds its text control `control`, the
/// one row a text control has, mapping its parameter as it is; `None` for a control that
/// is no text control.
fn text_row(definition: &'static ProcessingDefinition, control: &str) -> Option<&'static Mapping> {
    let text = definition.control(control)?;
    if !matches!(text.kind, ControlKind::Text { .. }) {
        return None;
    }
    let rows = definition.mapping.iter();
    rows.filter(|row| row.control == text.id)
        .find(|row| matches!(row.map, mapping::Map::Same))
}

/// `row`'s operation, with the parameters its instance renders with for `edit` on
/// `image`: what the tools' bindings set over the operation's defaults for the photo,
/// `base`'s, those alone where the edit plans no such instance, as while the tool is off.
fn params<'a>(
    edit: &Edit,
    tools: &[&dyn ProcessingTool],
    operations: &[&'a dyn Operation],
    (image, base): (&ImageContext, &Base),
    row: &Mapping,
) -> Option<(&'a dyn Operation, ParamValues)> {
    let owned = row.param;
    let operation = (operations.iter().copied()).find(|op| op.manifest().id == owned.operation)?;
    let bound = edit::instances_over(edit, operations, tools, image, base);
    let instance = (bound.instances.into_iter())
        .find(|i| i.operation.manifest().id == owned.operation && i.number == owned.instance);
    let set = instance.map(|instance| instance.params).unwrap_or_default();
    let defaults = base.params(owned.operation)?;
    let params = (operation.schema().resolve_over(defaults, &set)).ok()?;
    Some((operation, params))
}

/// After a `SetControl` of `tool`'s `control` on `edit`: where it is a text control, the
/// follow writes of the name it now holds, what its operation gives for it
/// ([`Operation::text_chosen`]) as the controls that own those parameters in the tool's
/// mapping table, written as a `SetControls` writes them, kept. Nothing for any other
/// control, or where the operation gives nothing. A parameter the table maps to no
/// control is left as the binding sets it. A value no control can hold is the tool's
/// failure, [`EditError::FollowFailed`], and the change is refused.
pub(super) fn chosen(
    edit: &mut Edit,
    (tool, control): (&dyn ProcessingTool, &str),
    tools: &[&dyn ProcessingTool],
    operations: &[&dyn Operation],
    (photo, image, base): (&ImageContext, &ImageContext, &Base),
) -> Result<(), EditError> {
    let definition = tool.definition();
    let Some(row) = text_row(definition, control) else {
        return Ok(());
    };
    let Some((operation, params)) = params(edit, tools, operations, (photo, base), row) else {
        return Ok(());
    };
    let writes = operation.text_chosen(row.param.param, &params, photo);
    if writes.is_empty() {
        return Ok(());
    }
    let mut values = ParamValues::new();
    for (param, value) in writes {
        values.set(param, value);
    }
    let mut written = Params::new();
    written.set(row.param.operation, row.param.instance, values);
    let controls =
        mapping::unbind(definition, &written).map_err(|unbound| EditError::FollowFailed {
            tool: definition.tool.id,
            control: row.control,
            message: unbound.to_string(),
        })?;
    let controls: Vec<(String, ControlValue)> = (controls.iter())
        .map(|(control, value)| (control.to_owned(), value.clone()))
        .collect();
    if controls.is_empty() {
        return Ok(());
    }
    edit.set_controls(tool, &controls, image, base)
}
