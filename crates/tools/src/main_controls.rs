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

//! A tool's main controls (decision 152; `docs/tools/README.md`, rule 16): the controls,
//! groups and widgets it declares in [`ToolDefinition::main_controls`], which a workspace
//! with Main controls first on shows, the rest behind More.

use std::collections::BTreeSet;

#[cfg(doc)]
use crate::ToolDefinition;
use crate::{DefinitionError, GroupKind, LineStart, ProcessingDefinition, Row};

/// The control of a tool's Method row, which chooses how the tool works, as Dynamic range's
/// tone mapper and Demosaic's algorithm: always a main control (rule 7).
pub const METHOD: &str = "method";

impl ProcessingDefinition {
    /// Whether its main controls hold together (decision 152): each names a row of its
    /// page, a control, preset row or coordinate a row shows, a group, a line's label or
    /// a widget, outside its options groups, and none an options group or a row only
    /// inside one, never shown first (rule 8); and a tool with a Method row lists it
    /// (rule 7). An empty list, the tool shown whole, always does.
    pub(crate) fn check_main_controls(&self) -> Result<(), DefinitionError> {
        let main = self.tool.main_controls;
        if main.is_empty() {
            return Ok(());
        }
        let mut inside = Vec::new();
        for row in self.rows() {
            if let Row::Group(group) = row
                && group.kind == GroupKind::Options
            {
                within(group.rows, &mut inside);
            }
        }
        let mut named = BTreeSet::new();
        let mut options = BTreeSet::new();
        let mut method = false;
        for row in self.rows() {
            method |= row.controls().contains(&METHOD);
            let in_options = matches!(row, Row::Group(group) if group.kind == GroupKind::Options)
                || inside.iter().any(|inside| std::ptr::eq(*inside, row));
            let names = if in_options { &mut options } else { &mut named };
            names.extend(row.controls());
            match row {
                Row::Group(group) => {
                    names.insert(group.id);
                }
                Row::Preset { preset, .. } => {
                    names.insert(preset);
                }
                Row::Line {
                    start: LineStart::Label(label),
                    ..
                } => {
                    names.insert(label);
                }
                Row::Custom { widget, .. } => {
                    names.insert(widget.id());
                }
                _ => {}
            }
        }
        for &id in main {
            if !named.contains(id) && options.contains(id) {
                return Err(DefinitionError::MainControlOptions(id));
            } else if !named.contains(id) {
                return Err(DefinitionError::MainControlUnknown(id));
            }
        }
        if method && !main.contains(&METHOD) {
            return Err(DefinitionError::MainControlsMethod);
        }
        Ok(())
    }
}

/// Every row inside `rows`, at any depth, into `out`.
fn within(rows: &'static [Row], out: &mut Vec<&'static Row>) {
    for row in rows {
        out.push(row);
        within(row.rows(), out);
    }
}

#[cfg(test)]
mod tests;
