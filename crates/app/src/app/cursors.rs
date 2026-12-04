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

//! The colour pickers' commands (decision 79) and the cursors that choose them (decision
//! 104; `docs/cursors.md`): a picker's command sent and shown at once, the picker on turned
//! off, and what the cursors' readiness reads of the photo and the cursor chosen ask of the
//! pickers each frame. The cursors' own state is the shell's.

use std::path::Path;
use std::time::Instant;

use apertrust_engine::session::{Command, PickKeys, PickerCommand, PickerRef};
use apertrust_ui::components::PickerAction;
use apertrust_ui::translator;
use eframe::egui;

use crate::tool_panel::Change;
use crate::{App, controls_opening, cursors, pickers, view_only_words};

impl App {
    /// Sends a colour picker's command (decision 79) and shows what it asks at once: a
    /// picker turned on, with the focus moved to the photo, or off, and a region moved; the
    /// live region waits for the reading of a command that applies one, and the save
    /// state, for a command that completes a change, for the values its pick reports.
    pub(crate) fn send_picker(&mut self, command: PickerCommand, ctx: &egui::Context) -> u64 {
        // The person's own `Off`, from the picker's button or its keys on the photo, is
        // said by nothing more (decision 104).
        let off = command == PickerCommand::Off;
        let showing = pickers::Showing::of(&command, self.mirror.tools());
        // A tool's pick is a change on the edit, which the session answers with a
        // write, or the edit reported held where it wrote nothing; the Colour picker's
        // writes nothing.
        let completes = pickers::completes_edit(&command, self.mirror.pickers.active());
        let number = self.session.send(Command::Picker(command));
        if off {
            self.shell
                .cursors
                .mode
                .ending(number, cursors::Ended::Asked);
        }
        let mirror = &mut self.mirror;
        if completes {
            mirror.saving.sent(number, true, Instant::now());
        }
        showing.sent(
            number,
            &mut mirror.pickers,
            &mut self.picker_said,
            &mirror.values,
            ctx,
        );
        number
    }

    /// Keeps what the cursors' readiness reads of the photo up to date for this frame
    /// (decision 104): why no pick can be made, the photo still opening or open for
    /// viewing only, as a tool's picker button says, and the photo open.
    pub(crate) fn follow_cursors(&mut self, ctx: &egui::Context) {
        let words = translator(ctx);
        let why = controls_opening(&self.mirror, &words);
        self.shell.cursors.pick_why = why.or_else(|| view_only_words(&self.mirror, &words));
        self.shell.cursors.pick_photo = self.mirror.photo.asked().map(Path::to_owned);
        let mut tools = self.mirror.values.tools.iter();
        self.shell.cursors.pick_hidden = tools.find(|state| state.hidden).map(|state| state.tool);
    }

    /// Does what the person's choice of a cursor this frame asks of the pickers (decision
    /// 104): a cursor other than the picker on's, Select by Esc among them, turns it off; a
    /// picker cursor turns its picker on as its button does, the same `On` from the area the
    /// picker holds, the well choosing the cursor as the picker turns on.
    pub(crate) fn follow_chosen_cursor(&mut self, ctx: &egui::Context) {
        let active = self.mirror.pickers.active();
        if self.shell.cursors.mode.ends(active) {
            self.picker_off(cursors::Ended::Asked, ctx);
        }
        if let Some(PickerRef::Tool { tool, picker }) = self.shell.cursors.mode.asked_picker(active)
        {
            let action = PickerAction::On { area: true };
            let keys = PickKeys::default();
            let change = Change::Picker {
                tool,
                picker,
                action,
                keys,
            };
            self.change(change, ctx);
        }
    }

    /// The chosen cursor's face pressed again: a picker cursor's turns its picker off, as a
    /// second press on its picker button does, and a mode cursor's chosen gives way to
    /// Select, as a second press on its mode's button does (`docs/cursors.md`, The well).
    pub(crate) fn cursor_again(&mut self, cursor: cursors::Cursor, ctx: &egui::Context) {
        if self
            .shell
            .cursors
            .mode
            .again(cursor, self.mirror.pickers.active())
        {
            self.picker_off(cursors::Ended::Asked, ctx);
        }
        let mode = cursors::registry()
            .entry(cursor)
            .is_some_and(cursors::Entry::mode);
        if let (true, cursors::Owner::Tool(tool)) = (mode, cursor.owner)
            && self.shell.cursors.mode.chosen() == cursor
        {
            self.shell.press_mode(tool, cursor.id, ctx);
        }
    }

    /// Turns the picker on off, screen readers hearing `why` as it does.
    pub(crate) fn picker_off(&mut self, why: cursors::Ended, ctx: &egui::Context) {
        let number = self.send_picker(PickerCommand::Off, ctx);
        self.shell.cursors.mode.ending(number, why);
    }
}
