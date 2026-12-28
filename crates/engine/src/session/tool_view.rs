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
//! alone (`ViewDef::alone`), and keeps them for colour balance's ranges. While one is on,
//! the scopes and the Colour picker read the edit's own frame beside it, rendered for them
//! alone ([`EditFrame`]), as darktable's preview pipe never shows the mask.

use apertrust_plugin::{Checkerboard, OperationView};

use super::view::viewport_limits;
use super::{Engine, Event, PhotoModeRef, SessionError, ViewRef, photo_mode};
use crate::edit;
use crate::pipeline::{self, Pipe};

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

/// The edit's own frame while a view is on, which the scopes and the Colour picker read in
/// place of the view's: the viewport pipe's plan without the view, at the live frame's
/// size, rendered beside it ([`pipeline::Pipeline::beside`]) only when they read a frame,
/// and kept while that plan's output stays the same; dropped as the view ends and by
/// [`super::Command::FreeMemory`].
pub(super) struct EditFrame {
    /// Its plan's output key.
    key: u64,
    size: [u32; 2],
    buffer: wgpu::Buffer,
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
        if on.is_none() {
            open.viewport.edit_frame = None;
        }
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
            open.viewport.edit_frame = None;
        }
        !renders
    }

    /// Where a turn keeps the frame shown while a view is on, a change the view plans out
    /// (Dynamic range's under Tone equalizer's zones) still changes the edit: the scopes and
    /// the Colour picker read its frame again where it is not the one kept beside the view.
    pub(super) fn edit_reread(&mut self, events: &mut Vec<Event>) {
        let Some(open) = self.open.as_ref().filter(|open| open.view.is_some()) else {
            return;
        };
        let kept = (open.viewport.edit_frame.as_ref()).map(|kept| (kept.key, kept.size));
        let Some((buffer, size)) = self.edit_readable() else {
            return;
        };
        let open = self.open.as_ref().expect("a photo open");
        let now = (open.viewport.edit_frame.as_ref()).map(|kept| (kept.key, kept.size));
        if now != kept {
            self.count(&buffer, size, self.applied, events);
            self.sample(&buffer, size, events);
        }
    }

    /// The edit's frame while a view is on, where the scopes or the Colour picker read it.
    fn edit_readable(&mut self) -> Option<(wgpu::Buffer, [u32; 2])> {
        let counts = self.scopes.graphs.is_some() && !self.scopes.failed;
        let colour_picker = self.pickers.on_picker() == Some(PhotoModeRef::ColourPicker);
        if !counts && !colour_picker {
            return None;
        }
        self.edit_frame()
    }

    /// What the scopes and the active picker read of the live frame in `buffer`, of `size`
    /// pixels: that frame, or while a view is on the edit's own beside it
    /// ([`Self::edit_frame`]), and nothing where that cannot be rendered, or neither the
    /// scopes nor the Colour picker read a frame, a tool's picker measuring nothing under a
    /// view, so no edit's frame is rendered for nothing.
    pub(super) fn frame_read(
        &mut self,
        buffer: &wgpu::Buffer,
        size: [u32; 2],
    ) -> Option<(wgpu::Buffer, [u32; 2])> {
        if self.open.as_ref().is_none_or(|open| open.view.is_none()) {
            return Some((buffer.clone(), size));
        }
        self.edit_readable()
    }

    /// The edit's own frame while a view is on ([`EditFrame`]): the one kept where its plan's
    /// output is the same, else rendered beside the live pipe's, at its size, reading its
    /// cache points in place. Nothing where the plan fails, no live pipeline is built, or
    /// the render fails, which is logged; the frames go on.
    fn edit_frame(&mut self) -> Option<(wgpu::Buffer, [u32; 2])> {
        let (open, (width, height)) = (self.open.as_ref()?, self.size?);
        let pipeline = open.viewport.pipeline.as_ref();
        // At the live frame's own size, a slider drag's lower one too (decision 132), and
        // within its own limits, zoomed the smaller ones that tile it beside the detail
        // (decision 99), so it starts from the cache points the live pipe holds.
        let (pipe, limits) = match (pipeline, open.viewport.fitted_limits) {
            (Some(pipeline), Some(limits)) => (pipeline.plan().pipe, limits),
            _ => (
                Pipe::Viewport { width, height },
                viewport_limits(&self.limits, [width, height], &open.raw.sensor),
            ),
        };
        let live = photo_mode::live(&open.image, open.photo_mode.as_ref(), None);
        let bound = edit::instances_over(
            &open.shown(),
            self.operations,
            &self.tools,
            &live,
            &open.base,
        );
        let plan = pipeline::plan(&bound.instances, &live, open.raw.sensor, pipe, &limits);
        let plan = plan
            .inspect_err(
                |error| tracing::debug!(target: "pipe", "no edit beside the view: {error}"),
            )
            .ok()?;
        let key = plan.operations.last()?.key;
        let desc = plan.output().1;
        let size = [desc.width, desc.height];
        if let Some(kept) =
            (open.viewport.edit_frame.as_ref()).filter(|kept| (kept.key, kept.size) == (key, size))
        {
            return Some((kept.buffer.clone(), size));
        }
        // With no live pipeline, nothing holds the cache points it reads.
        pipeline?;
        let budget = self.still_budget(open);
        let (rendered, error) = self.caught(|engine| {
            let pipeline = (engine.open.as_mut())?.viewport.pipeline.as_mut()?;
            Some(pollster::block_on(pipeline.beside(
                &engine.gpu,
                &plan,
                budget,
            )))
        });
        #[cfg(test)]
        {
            self.seams.edit_frames += 1;
        }
        let open = self.open.as_mut()?;
        open.viewport.edit_frame = None;
        let rendered = rendered?;
        if let Some(error) = error.or_else(|| rendered.as_ref().err().map(ToString::to_string)) {
            tracing::error!(target: "pipe", "no edit beside the view: {error}");
            return None;
        }
        let buffer = rendered.ok()?;
        open.viewport.edit_frame = Some(EditFrame {
            key,
            size,
            buffer: buffer.clone(),
        });
        Some((buffer, size))
    }
}
