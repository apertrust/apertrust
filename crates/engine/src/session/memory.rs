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

//! Freeing what the engine can render again (`Command::FreeMemory`, decision 122;
//! `docs/engine.md`, Freeing memory): as a client leaves the screen, or is short of memory,
//! the open photo's zoomed detail goes, and its fitted pipeline is trimmed to its kernels
//! and the raw stage's output; the frame shown stays in its display buffers.

use super::{DetailPending, Engine, Event};
use crate::pipeline;

impl Engine {
    /// [`super::Command::FreeMemory`], last in its turn: the open photo's detail pipeline
    /// dropped, with its whole-image results and its display pair, which a client holding
    /// the frame shown still draws from; the edited thumbnail owed started, as a departure
    /// starts it, its still reading the live pipeline first; the edit's frame kept beside a
    /// view dropped; and its fitted pipeline trimmed to its kernels and the raw stage's
    /// output ([`pipeline::Pipeline::trim`]), which the next render builds it again from.
    /// Nothing is rendered, and the session's display buffers, the frame shown, stay.
    /// Logged under `-d memory`. With no photo live, nothing.
    pub(super) fn free_memory(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        if open.viewport.pipeline.is_none() {
            // A detail is never built without the fitted pipeline it reads.
            tracing::debug!(target: "memory", "free memory: nothing to free");
            return;
        }
        // The detail first, as a photo leaving drops it, keeping its kernels, so a detail
        // built again compiles none; where its frame is shown, its place, so a view
        // elsewhere renders again; and where a drag left it pending, that its render is
        // owed, so the drag's end renders it.
        let detail = open.viewport.detail.take().map(|detail| {
            open.viewport.freed_detail = detail.shown.then_some((detail.region, detail.scale));
            open.viewport.freed_pending = detail.pending == Some(DetailPending::Drag);
            let kernels = detail.results.kernels().clone();
            (kernels, detail.bytes())
        });
        // The edited thumbnail the photo owes, which a still makes from the live pipeline:
        // started now, as a departure starts it, before that pipeline goes.
        self.thumbnail_tick(true);
        let Some(open) = &mut self.open else {
            return;
        };
        // The edit's frame kept beside a view, which the next reading renders again.
        open.viewport.edit_frame = None;
        let Some(fitted) = open.viewport.pipeline.take() else {
            return;
        };
        // Its input, the uploaded raw, is the photo's, which it keeps.
        let held = fitted.bytes() - fitted.plan().input.buffer_size();
        let mut trimmed = fitted.trim();
        let kept = trimmed.bytes();
        let detail = detail.map_or(0, |(kernels, bytes)| {
            trimmed.take_kernels(&kernels);
            bytes
        });
        // The session keeps the kernels too, for the next photo, should this one close
        // before it renders again.
        self.kernels = trimmed.kernels().clone();
        open.viewport.trimmed = Some(trimmed);
        tracing::debug!(
            target: "memory",
            "free memory: {:.0} MiB freed, the raw stage's output's {:.0} MiB kept",
            pipeline::mebibytes(held - kept + detail),
            pipeline::mebibytes(kept)
        );
    }

    /// With the memory freed, a reading `due` with no change to the edit, a tool's picker
    /// turned on or moved or a reading photo mode's place moved, is measured by the frame
    /// that builds the pipeline again from the raw stage's output it kept: that frame
    /// rendered and sent. Whether it was.
    pub(super) fn render_freed(&mut self, due: bool, events: &mut Vec<Event>) -> bool {
        let freed = (self.open.as_ref()).is_some_and(|open| {
            open.viewport.pipeline.is_none() && open.viewport.trimmed.is_some()
        });
        if !freed || !due {
            return false;
        }
        match self.render(std::time::Instant::now(), false, events) {
            Ok(Some(frame)) => events.push(Event::Frame(frame)),
            Ok(None) => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        true
    }
}
