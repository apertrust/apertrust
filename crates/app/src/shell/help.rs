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

//! Help asked of the shell (decision 97; `docs/gui.md`, Help and the Apertrust Guide): a
//! tool's topic for its ⋯'s Help, a place's for its menu's Help or its footer's, and a
//! link's of Learn's panel, asked of the app as [`Ask::Help`], which opens the Apertrust
//! Guide's page ([`crate::help`]).

use apertrust_ui::components::{Learn, Toolbar};
use apertrust_ui::translator;
use eframe::egui;

use crate::Shell;
use crate::actions::ActionId;
use crate::help::Place;
use crate::learn;
use crate::shell::Ask;

impl Shell {
    /// Help for `tool`, a Tools panel tool: the Guide's page of its topic, from its kind and
    /// its id. Nothing for an id that is no tool's.
    pub(crate) fn help_on_tool(&mut self, tool: &str) {
        if let Some(topic) = apertrust_tools::help::tool(tool) {
            self.ask(Ask::Help(Some(topic)));
        }
    }

    /// Help for `place`: the Guide's page of its topic.
    pub(crate) fn help_on(&mut self, place: Place) {
        self.ask(Ask::Help(Some(place.topic())));
    }

    /// Learn (`Intent::Learn`): its panel opened, or closed where it is open, as a second
    /// press on its button closes it.
    pub(crate) fn flip_learn(&self, ctx: &egui::Context) {
        if Learn::is_open(ctx) {
            Learn::close(ctx);
        } else {
            Learn::open(ctx);
        }
    }

    /// Learn's panel while it is open, hung under Learn's button as the Toolbar drew it this
    /// frame, else under », else under the Toolbar's end; closed while the Toolbar is
    /// customised, when it gives no anchor, and whenever a dialog is open (`dialog`, the
    /// frame's [`State::dialog`](crate::actions::State::dialog)), leaving the dialog its keys
    /// and the focus, as the menu button's menu does. A link chosen asks for its page, as
    /// Help does.
    pub(crate) fn learn(&mut self, ctx: &egui::Context, dialog: bool) {
        if !Learn::is_open(ctx) {
            return;
        }
        if dialog {
            Learn::dismiss(ctx);
            return;
        }
        let Some(anchor) = Toolbar::anchor(ctx, ActionId::LEARN.0) else {
            Learn::close(ctx);
            return;
        };
        let chosen = learn::panel(&translator(ctx)).show(ctx, anchor);
        if let Some(page) = chosen.as_deref().and_then(learn::page) {
            self.ask(Ask::Help(page));
        }
    }

    /// `chosen` in a menu of `place`, the browser bar's options or the Browser's own, the
    /// Tools panel's ⋮ or the toolbar menu: Help asked for the place's page where it is
    /// `help`, which then has nothing left to run; any other action left to run.
    pub(crate) fn place_help(
        &mut self,
        chosen: Option<ActionId>,
        place: Place,
    ) -> Option<ActionId> {
        if chosen != Some(ActionId::HELP) {
            return chosen;
        }
        self.help_on(place);
        None
    }
}
