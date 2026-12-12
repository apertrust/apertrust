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

//! The View on (decision 107, rule 6; `docs/session-protocol.md`, Views): one tool's view
//! on the photo in place of the render, as the tone equalizer's zones, one across the
//! edit. View state the open photo holds, as `Hide`'s, never the edit's: its operation
//! and word go to the live frame's plans alone ([`super::Open::live_image`]), whose
//! planner leaves out the operations after it but those that move pixels for a view shown
//! alone (`ViewDef::alone`), and keeps them for colour balance's ranges.

use apertrust_plugin::{Checkerboard, OperationView};

use super::{Engine, SessionError, ViewRef};
use crate::edit;

/// The view on: its tool, its id, the operation that shows it and the checkerboard the
/// client sent with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ViewOn {
    pub(super) tool: &'static str,
    pub(super) view: &'static str,
    operation: &'static str,
    checkerboard: Checkerboard,
}

impl ViewOn {
    /// As a plan's image context holds it ([`apertrust_plugin::ImageContext::view`]).
    pub(super) fn operation_view(&self) -> OperationView {
        OperationView {
            operation: self.operation.to_owned(),
            view: self.view.to_owned(),
            checkerboard: self.checkerboard,
        }
    }
}

impl Engine {
    /// [`super::Command::ShowView`]: whether the view on changed; nothing with no photo
    /// open. A tool the session lacks, a view it does not declare, and one of a tool the
    /// live frame does not render are refused.
    pub(super) fn show_view(&mut self, view: Option<ViewRef>) -> Result<bool, SessionError> {
        let on = match view {
            None => None,
            Some(ViewRef {
                tool,
                view,
                checkerboard,
            }) => {
                let found = edit::tool(&self.tools, &tool)?;
                let Some(declared) = found.definition().view_shown(&view) else {
                    return Err(SessionError::UnknownView { tool, view });
                };
                let Some(open) = &self.open else {
                    return Ok(false);
                };
                if !open.shown().is_on(found) {
                    return Err(SessionError::ViewOff { tool, view });
                }
                Some(ViewOn {
                    tool: found.definition().tool.id,
                    view: declared.id,
                    operation: declared.operation,
                    checkerboard,
                })
            }
        };
        let Some(open) = &mut self.open else {
            return Ok(false);
        };
        Ok(std::mem::replace(&mut open.view, on) != on)
    }

    /// Ends the view on where its tool no longer renders in the live frame, turned off,
    /// reset or hidden by `Hide`, by any command of the batch: whether it ended.
    pub(super) fn view_ended(&mut self) -> bool {
        let Some(open) = &mut self.open else {
            return false;
        };
        let Some(on) = open.view else {
            return false;
        };
        let renders = edit::tool(&self.tools, on.tool).is_ok_and(|tool| open.shown().is_on(tool));
        if !renders {
            open.view = None;
        }
        !renders
    }
}
