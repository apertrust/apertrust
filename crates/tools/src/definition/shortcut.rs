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

//! A tool's default shortcuts (decision 98; `docs/gui.md`, Actions after darktable).

use std::collections::BTreeSet;

use super::DefinitionError;
#[cfg(doc)]
use super::{End, ToolDefinition};

/// One of a processing tool's default shortcuts ([`ToolDefinition::shortcuts`]): plain
/// data of the tool's own, which the app reads into its registry's action, so the tools
/// never depend on the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutDef {
    /// One of the tool's own actions, an [`End::Action`]'s id or an item of its menu, as
    /// a context menu item names one, never a menu's button, which runs nothing: the app's
    /// registry holds it as `tool-<tool>-<action>`.
    pub action: &'static str,
    /// Its key with its modifiers, in the form the app's keys are written in, Qt's
    /// portable one (`X`, `Ctrl+Shift+R`). The app refuses one it cannot read, or one
    /// another action takes.
    pub key: &'static str,
}

/// Whether `shortcuts` hold together: each names one of the tool's actions, `runnable`,
/// those a context menu may name, on a key.
pub(super) fn check_shortcuts(
    shortcuts: &[ShortcutDef],
    runnable: &BTreeSet<&str>,
) -> Result<(), DefinitionError> {
    for shortcut in shortcuts {
        if !runnable.contains(shortcut.action) {
            return Err(DefinitionError::UnknownShortcutAction(shortcut.action));
        }
        if shortcut.key.trim().is_empty() {
            return Err(DefinitionError::ShortcutKey(shortcut.action));
        }
    }
    Ok(())
}
