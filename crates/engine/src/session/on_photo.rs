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

//! Show on photo in the session (decision 124; `docs/session-protocol.md`): the one tool
//! whose controls the client shows on the photo,
//! [`Command::OnPhoto`](super::Command::OnPhoto), kept across photos, and its operations
//! given to the live frame's plans alone as `ImageContext::on_photo`
//! ([`Open::live_image`]), never an export's, a thumbnail's or a still's.

use std::borrow::Cow;

use apertrust_plugin::ImageContext;

use super::{Engine, Open, SessionError};
use crate::edit;

impl Engine {
    /// [`Command::OnPhoto`](super::Command::OnPhoto): `tool` shown on the photo, or none.
    /// Returns whether the open photo's live frame changes: an operation of the tool shown
    /// before or now is in its shown edit. A tool the session lacks is refused.
    pub(super) fn show_on_photo(&mut self, tool: Option<&str>) -> Result<bool, SessionError> {
        let tool = tool
            .map(|tool| edit::tool(&self.tools, tool).map(|tool| tool.definition().tool.id))
            .transpose()?;
        if tool == self.view.on_photo {
            return Ok(false);
        }
        self.view.on_photo = tool;
        let operations = self.on_photo_operations();
        let Some(open) = &mut self.open else {
            return Ok(false);
        };
        let before = std::mem::replace(&mut open.on_photo, operations);
        let shown = edit::instances(&open.shown(), self.operations, &self.tools, &open.image);
        let either = |id: &str| before.iter().chain(&open.on_photo).any(|op| op == id);
        Ok(shown
            .instances
            .iter()
            .any(|instance| either(instance.operation.manifest().id)))
    }

    /// The operations of the tool shown on the photo, each once, as it owns their
    /// parameters; none where no tool is shown.
    pub(super) fn on_photo_operations(&self) -> Vec<String> {
        let Some(tool) = self.view.on_photo else {
            return Vec::new();
        };
        let Ok(tool) = edit::tool(&self.tools, tool) else {
            return Vec::new();
        };
        let mut operations: Vec<String> = Vec::new();
        for owned in tool.owns() {
            if !operations.iter().any(|op| op == owned.operation) {
                operations.push(owned.operation.to_owned());
            }
        }
        operations
    }
}

impl Open {
    /// The image context the live frame is planned with ([`live`]).
    pub(super) fn live_image(&self) -> Cow<'_, ImageContext> {
        live(&self.image, &self.on_photo)
    }
}

/// The image context the live frame is planned with: the photo's `image`, with the
/// operations of the tool shown on the photo as `on_photo`; the photo's own where none is
/// shown. Of the open photo's fields alone, so a render can borrow them beside its others.
pub(super) fn live<'a>(image: &'a ImageContext, on_photo: &[String]) -> Cow<'a, ImageContext> {
    if on_photo.is_empty() {
        return Cow::Borrowed(image);
    }
    Cow::Owned(ImageContext {
        on_photo: on_photo.to_vec(),
        ..image.clone()
    })
}
