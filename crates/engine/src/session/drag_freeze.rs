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

//! A slow slider drag that freezes a heavy operation's whole-image results through the
//! session (decision 176; `docs/engine.md`, The live frame in bounded submissions): the
//! gesture's choice with decision 132's scale, [`DragChoice`](pipeline::DragChoice), made
//! once at the first step whose passes all have times, from which its steps are planned in the frozen layout
//! until a batch that is not its step renders the ordinary layout exactly
//! ([`Engine::holds`](super::Engine::holds)); a tool's picker and the readouts measure
//! nothing meanwhile, as in a lowered render.

use apertrust_plugin::ImageContext;
use apertrust_tools::ProcessingTool;

use crate::pipeline::{self, Instance};

/// `image` as a frozen step's plan takes it (decision 176): `ImageContext::drag_freeze`
/// set, so its operations' `prepare` lays out the frozen layout.
pub(super) fn frozen_image(image: &ImageContext) -> ImageContext {
    ImageContext {
        drag_freeze: true,
        ..image.clone()
    }
}

/// Whether a drag of `tool` moves pixels at this step: one of the operations it binds
/// among `instances` returns a geometry for its parameters (decision 16), so whole-image
/// results kept from an earlier step would be misplaced against the moved image, and the
/// drag never freezes (decision 176).
pub(super) fn moves_pixels(
    tool: &dyn ProcessingTool,
    instances: &[Instance],
    image: &ImageContext,
) -> bool {
    let owned = tool.owns();
    (instances.iter()).any(|instance| {
        let id = instance.operation.manifest().id;
        owned.iter().any(|owned| owned.operation == id) && pipeline::moves_pixels(instance, image)
    })
}
