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

//! The cursors as the shell chooses them (decision 104; `docs/cursors.md`): a cursor chosen
//! by its face, its line or its key, a photo mode's cursor's photo mode followed as it
//! turns on and off, and the cursors' well as the Toolbar draws it. The cursors themselves
//! are [`crate::cursors`]'s.

use std::path::PathBuf;

use apertrust_engine::session::ToolState;
use apertrust_ui::{Translator, translator};
use eframe::egui;

use crate::mirror::Mirror;
use crate::{Shell, cursors};

/// The cursors as the shell keeps them (decision 104; `docs/cursors.md`): the cursor
/// chosen, and what their readiness reads of the photo, kept up to date by the app before
/// each frame. None of it is kept in settings.
pub(crate) struct CursorsView {
    /// The cursor chosen, each group's active one and A held (decision 104): Select at
    /// every start, never saved; a photo mode's cursor chosen exactly while it is on.
    pub(crate) mode: cursors::Mode,
    /// Why no pick can be made on the photo now, and the photo open, as the cursors'
    /// readiness reads them, kept up to date by the app before each frame
    /// ([`App::follow_cursors`](crate::App::follow_cursors)).
    pub(crate) pick_why: Option<String>,
    pub(crate) pick_photo: Option<PathBuf>,
    /// The tool the session reports hidden from the view (`Command::Hide`, for H's planned
    /// peek), whose picks wait for it, kept up to date as `pick_why` is.
    pub(crate) pick_hidden: Option<&'static str>,
    /// The pickers and the cursors' actions their tools refuse on the values shown, with
    /// why, kept up to date as `pick_why` is ([`cursors::Context::refused`]).
    pub(crate) refused: Vec<(&'static str, &'static str, String)>,
    /// The states of the tools that declare items for a group's list, as their panels show
    /// them, kept up to date as `pick_why` is (decision 161).
    pub(crate) item_states: Vec<ToolState>,
}

impl Default for CursorsView {
    /// Select chosen, with nothing known of the photo.
    fn default() -> CursorsView {
        CursorsView {
            mode: cursors::Mode::new(),
            pick_why: None,
            pick_photo: None,
            pick_hidden: None,
            refused: Vec::new(),
            item_states: Vec::new(),
        }
    }
}

impl Shell {
    /// Chooses `cursor`, as its face, its line in its group's list or its key asks; a
    /// photo mode's cursor's photo mode turns on, unless it cannot turn on now, its cursor
    /// then never chosen, and the cursor is chosen as it does (`docs/cursors.md`, A cursor;
    /// [`App::follow_chosen_cursor`](crate::App::follow_chosen_cursor)). Its tool's section is neither opened nor scrolled to.
    pub(crate) fn choose_cursor(&mut self, cursor: cursors::Cursor, ctx: &egui::Context) {
        if self.cursor_ready(cursor, ctx).is_err() {
            return;
        }
        self.cursors.mode.choose(cursor);
    }

    /// Whether `cursor` can act now, or why not, in the interface's words (`cursors::ready`);
    /// one the registry lacks acts as nothing and is never refused.
    pub(crate) fn cursor_ready(
        &self,
        cursor: cursors::Cursor,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        let words = translator(ctx);
        let cx = self.cursor_context(&words, ctx.os());
        (cursors::registry().entry(cursor)).map_or(Ok(()), |entry| cursors::ready(entry, &cx))
    }

    /// What the cursors' readiness reads of the shell this frame, said in `words` on `os`.
    fn cursor_context<'a>(
        &'a self,
        words: &'a Translator,
        os: egui::os::OperatingSystem,
    ) -> cursors::Context<'a> {
        cursors::Context {
            why: self.cursors.pick_why.as_deref(),
            hidden: self.cursors.pick_hidden,
            refused: &self.cursors.refused,
            settings: &self.tool_settings,
            photo: self.cursors.pick_photo.as_deref(),
            words,
            os,
        }
    }

    /// Follows the photo mode on as `mirror` shows it, of any kind, from the `PhotoMode`
    /// fact (decisions 104 and 124; `docs/cursors.md`, A cursor): its cursor chosen while
    /// it is on, whichever door turned it on, and Select, or the cursor the person chose, as
    /// it turns off; screen readers hear it turn on and off, with why where the person did
    /// not ask. A reason noted for a command the session has answered with the photo mode
    /// still on goes.
    pub(crate) fn follow_photo_mode(&mut self, mirror: &Mirror, words: &Translator) {
        let open = mirror.photo.open();
        let (on, through) = (mirror.photo_modes.active(), mirror.photo_modes.through());
        if let Some(turned) = self.cursors.mode.follow(on, open, through) {
            let text = cursors::turned_words(words, mirror.tools(), &turned, open, &mirror.values);
            self.cursors.mode.say_turned(text);
        }
        self.cursors.mode.answered(mirror.values.through);
    }

    /// The cursors' well as this frame draws it (decision 104): the mode's cursors with
    /// their words, keys and readiness; disabled while no photo is shown, `photo`.
    pub(crate) fn well(&self, ctx: &egui::Context, photo: bool) -> cursors::Well {
        let words = translator(ctx);
        let cx = self.cursor_context(&words, ctx.os());
        cursors::Well::new(
            &self.cursors.mode,
            &cx,
            &self.registry,
            &self.keymap,
            ctx.os(),
            photo,
            &self.cursors.item_states,
        )
    }
}
