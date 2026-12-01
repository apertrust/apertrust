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
//! by its face, its line or its key, a picker cursor's picker followed as it turns on and
//! off, and the cursors' well as the Toolbar draws it. The cursors themselves are
//! [`crate::cursors`]'s.

use apertrust_ui::{Translator, translator};
use eframe::egui;

use crate::mirror::Mirror;
use crate::{Shell, cursors};

impl Shell {
    /// Chooses `cursor`, as its face, its line in its group's list or its key asks; a
    /// picker cursor's picker turns on, unless it cannot turn on now, its cursor then never
    /// chosen, and the cursor is chosen as it does (`docs/cursors.md`, A cursor;
    /// [`App::follow_chosen_cursor`](crate::App::follow_chosen_cursor)). Its tool's section is neither opened nor scrolled to.
    pub(crate) fn choose_cursor(&mut self, cursor: cursors::Cursor, ctx: &egui::Context) {
        let words = translator(ctx);
        let cx = cursors::Context {
            why: self.pick_why.as_deref(),
            hidden: self.pick_hidden,
            settings: &self.tool_settings,
            photo: self.pick_photo.as_deref(),
            words: &words,
        };
        if cursors::registry()
            .entry(cursor)
            .is_some_and(|entry| cursors::ready(entry, &cx).is_err())
        {
            return;
        }
        self.cursors.choose(cursor);
    }

    /// Follows the picker on as `mirror` shows it (decision 104; `docs/cursors.md`, A
    /// cursor): its cursor chosen while it is on, whichever door turned it on, and Select,
    /// or the cursor the person chose, as it turns off; screen readers hear it turn on and
    /// off, with why where the person did not ask. A reason noted for a command the session
    /// has answered with the picker still on goes.
    pub(crate) fn follow_picker(&mut self, mirror: &Mirror, words: &Translator) {
        let open = mirror.photo.open();
        let (on, through) = (mirror.pickers.active(), mirror.pickers.through());
        if let Some(turned) = self.cursors.follow(on, open, through) {
            let text = cursors::turned_words(words, mirror.tools(), &turned, open, &mirror.values);
            self.cursors.say_turned(text);
        }
        self.cursors.answered(mirror.values.through);
    }

    /// The cursors' well as this frame draws it (decision 104): the mode's cursors with
    /// their words, keys and readiness; disabled while no photo is shown, `photo`.
    pub(crate) fn well(&self, ctx: &egui::Context, photo: bool) -> cursors::Well {
        let words = translator(ctx);
        let cx = cursors::Context {
            why: self.pick_why.as_deref(),
            hidden: self.pick_hidden,
            settings: &self.tool_settings,
            photo: self.pick_photo.as_deref(),
            words: &words,
        };
        cursors::Well::new(&self.cursors, &cx, &self.keymap, ctx.os(), photo)
    }
}
