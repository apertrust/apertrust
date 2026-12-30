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

//! The window's end when its graphics device is lost (decision 145; `crate::lost`): checked
//! before a frame draws anything, and what is written and waited for before the app says so
//! and leaves.

use std::sync::Arc;

use eframe::App as _;
use eframe::egui;

use crate::lost::Saved;
use crate::{App, alerts, closing, settle};
use apertrust_engine::session::Command;
use apertrust_ui::translator;

impl App {
    /// Ends the app where the graphics device is lost, before the frame draws anything on
    /// it, and returns whether the end has begun, the frame then going no further: the top
    /// of `logic`, after which `ui` draws nothing while the end has begun. With the device
    /// whole it only notes the words the message is said in.
    pub(crate) fn end_if_lost(&mut self, ctx: &egui::Context) -> bool {
        self.lost.words(translator(ctx));
        if self.lost.begun() {
            return true;
        }
        let Some(reason) = self.lost.reason() else {
            return false;
        };
        self.end_for_lost(&reason, ctx);
        true
    }

    /// The device is lost, for `reason`: what the normal quit writes without anything that
    /// needs the GPU, the session's save of the edit waited for, then the message and the end.
    pub(crate) fn end_for_lost(&mut self, reason: &str, ctx: &egui::Context) {
        let ending = Arc::clone(&self.lost);
        // The window's callback holds the submit gate, which the session's turn under way
        // may wait for before the turn that saves: the end runs with it free.
        ending.released(|| ending.end(reason, || self.finish_lost(ctx)));
    }

    /// What Quit does before the app leaves: the window's place and the settings handed to
    /// the keeper, the session woken where the window found the loss first, and its word of
    /// it and of the edit's write waited for, bounded ([`crate::lost::Ending::wait_for`]), and the exit's own
    /// writes. Whether the edit is known to be saved: the session saves it as it tells the
    /// loss, so its word, with no write failed, no change left unconfirmed and no Metadata
    /// draft left unsent, says so.
    fn finish_lost(&mut self, ctx: &egui::Context) -> Saved {
        let size = ctx.input(|i| i.viewport_rect().size()) * ctx.zoom_factor();
        let placed = self.start.keeps_placement(size);
        settle(true, placed, &mut self.shell, &mut self.keeper, ctx);
        // A Metadata field's draft ended with no press is not sent, as Quit sends it: the
        // session refuses every change now, so it is not saved.
        let drafted = !(self.metadata.drafts(ctx, &translator(ctx), None)).is_empty();
        // An idle session blocks until a command comes, and the loss wakes nothing: a
        // command that changes nothing, which its turn refuses for the loss, runs the turn
        // that saves the edit and tells the loss.
        if !self.lost.was_told() {
            self.session.send(Command::FreeMemory);
        }
        let ending = Arc::clone(&self.lost);
        let saved = ending
            .wait_for(|| {
                self.drain(ctx);
                let writing = matches!(
                    closing::quit_edit(&self.mirror.saving),
                    alerts::Edit::Writing
                );
                (ending.was_told() && !writing).then(|| self.edit_is_saved())
            })
            .unwrap_or(Saved::Unconfirmed);
        self.on_exit();
        if drafted { Saved::Unconfirmed } else { saved }
    }

    /// Whether the edit is known to be on disk once the session has told the loss and no
    /// write is under way: the last write did not fail and no change is left unconfirmed,
    /// as one the session refused for the loss is, never having applied it, the open
    /// photo's or that of a photo left, whose record a photo switch keeps.
    fn edit_is_saved(&self) -> Saved {
        let saving = &self.mirror.saving;
        let failed = !matches!(closing::quit_edit(saving), alerts::Edit::Saved);
        if failed || saving.dropped() || saving.unconfirmed() {
            Saved::Unconfirmed
        } else {
            Saved::Yes
        }
    }
}
