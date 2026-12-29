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

//! `--set` and `--param`, the values `edit` writes into the saved edit and `export`
//! renders over it, as a client of the session sets them: tool controls, and parameters
//! no tool owns yet (decision 28).

use anyhow::{Context, Result};
use apertrust_engine::edit::{self, Edit};
use apertrust_engine::session;
use apertrust_plugin::{ImageContext, Operation};
use apertrust_tools::{Base, Control, ControlKind, ControlValue, ProcessingTool};

/// Values set on top of the saved edit, as a client of the session sets them: tool
/// controls, and parameters no tool owns yet (decision 28).
#[derive(Debug, Default, clap::Args)]
pub(crate) struct SetFlags {
    /// Set a tool's control, such as `colour_balance.contrast=20`, which keeps it;
    /// repeat for more.
    #[arg(long = "set", value_name = "TOOL.CONTROL=VALUE")]
    pub sets: Vec<String>,
    /// Set a parameter no tool owns yet, of an operation an unedited photo runs; any
    /// other is refused, since tools set it. Repeat for more.
    #[arg(long = "param", value_name = "OPERATION.PARAMETER=VALUE")]
    pub params: Vec<String>,
}

impl SetFlags {
    pub fn is_empty(&self) -> bool {
        self.sets.is_empty() && self.params.is_empty()
    }
}

/// One `--set TOOL.CONTROL=VALUE`, read: a value its control takes, which only the
/// photo's list of a choice's options may still refuse.
pub(crate) struct ControlSet<'m> {
    flag: &'m str,
    pub tool: &'m dyn ProcessingTool,
    control: &'static Control,
    value: ControlValue,
}

impl ControlSet<'_> {
    /// Whether it sets a choice, whose options depend on the photo (decision 30).
    pub fn is_choice(&self) -> bool {
        matches!(self.control.kind, ControlKind::Choice { .. })
    }
}

/// Reads each `--set`, refusing one that names no control or a value the control cannot
/// take, before any photo is decoded.
pub(crate) fn read_sets<'m>(
    sets: &'m [String],
    tools: &[&'m dyn ProcessingTool],
) -> Result<Vec<ControlSet<'m>>> {
    sets.iter()
        .map(|set| read_set(tools, set).with_context(|| format!("--set {set}")))
        .collect()
}

/// `TOOL.CONTROL=VALUE`.
fn read_set<'m>(tools: &[&'m dyn ProcessingTool], set: &'m str) -> Result<ControlSet<'m>> {
    let (target, text) = set.split_once('=').context("expected TOOL.CONTROL=VALUE")?;
    let (id, name) = target.split_once('.').context("expected TOOL.CONTROL")?;
    let tool = edit::tool(tools, id)?;
    let control = tool
        .definition()
        .control(name)
        .with_context(|| format!("{id} has no control {name}"))?;
    let value = control.parse(text)?;
    control.check(&value)?;
    Ok(ControlSet {
        flag: set,
        tool,
        control,
        value,
    })
}

/// Sets each control read on the photo `image`, with its tool's follow writes, then brings
/// back inside its range a number the change's move of a range leaves outside (decision
/// 30), as the session's `SetControl` does, its tool handed the stage it reads as the
/// session hands it (`session::for_tool`). A text control's choice writes none of the
/// operation's follow writes (`Operation::text_chosen`, decision 171) that the session's
/// `SetControl` writes: they reach the CLI with Lens Correction's rows.
pub(crate) fn set_controls(
    edit: &mut Edit,
    sets: &[ControlSet],
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    (image, base): (&ImageContext, &Base),
) -> Result<()> {
    for set in sets {
        let before = edit.clone();
        let written = edit::written(set.tool, set.control.id);
        let staged = &session::for_tool(set.tool, edit, tools, operations, image, base);
        edit.set_control(set.tool, set.control.id, set.value.clone(), staged, base)
            .and_then(|()| edit.follow(&before, set.tool, written, staged, base))
            .and_then(|fell| {
                tell_fell_back(edit, set.tool, &fell);
                edit.clamp(&before, &[set.tool], image, base)
            })
            .with_context(|| format!("--set {}", set.flag))?;
        // A change of its tool, which applies it where a saved end leaves it not applied,
        // as its step would (decision 78).
        let id = set.tool.definition().tool.id;
        if edit.tool(id) != before.tool(id) {
            edit.apply(id);
        }
    }
    Ok(())
}

/// Says on stderr each control a change's follow writes set to its declared fallback, which
/// the session tells as a notice (decision 126), with the value it was set to, as `edit`
/// shows values: `apertrust-cli: rotate_and_perspective.automatic_cropping fell back to
/// off`, where Rotate and Perspective's crop fit fails.
pub(crate) fn tell_fell_back(edit: &Edit, tool: &dyn ProcessingTool, fell: &[&str]) {
    let definition = tool.definition();
    let id = definition.tool.id;
    for name in fell {
        let value = (definition.control(name))
            .zip(edit.tool(id).and_then(|values| values.get(name)))
            .map(|(control, value)| control.text(value));
        if let Some(value) = value {
            eprintln!("apertrust-cli: {id}.{name} fell back to {value}");
        }
    }
}

/// Sets each `--param OPERATION.PARAMETER=VALUE`, which no photo changes.
pub(crate) fn set_params(
    edit: &mut Edit,
    params: &[String],
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
) -> Result<()> {
    for set in params {
        set_param(edit, operations, tools, set).with_context(|| format!("--param {set}"))?;
    }
    Ok(())
}

/// `OPERATION.PARAMETER=VALUE`.
fn set_param(
    edit: &mut Edit,
    operations: &[&dyn Operation],
    tools: &[&dyn ProcessingTool],
    set: &str,
) -> Result<()> {
    let (target, text) = set
        .split_once('=')
        .context("expected OPERATION.PARAMETER=VALUE")?;
    let (id, name) = target
        .split_once('.')
        .context("expected OPERATION.PARAMETER")?;
    let (_, param) = edit::unowned(operations, tools, id, name)?;
    edit.set_param(operations, tools, (id, 0), name, param.parse(text)?)?;
    Ok(())
}

#[cfg(test)]
mod tests;
