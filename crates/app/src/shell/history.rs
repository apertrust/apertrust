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

//! The History section as the shell carries it out (decision 78; `docs/history.md`, The
//! History tab): what its header and its steps ask beyond the session's commands, and a
//! step's menu (decision 91). The tab itself is [`crate::history`]'s.

use std::path::Path;

use apertrust_engine::session::{Command, History};
use eframe::egui;

use crate::actions::{ActionId, Emit, Intent, State, StepItem};
use crate::menus::{Opened, context_popup};
use crate::{Shell, history, menus, tool_panel};

impl Shell {
    /// Carries out what the History section's header and list asked for beyond the
    /// session's commands: its header's toggle, and a tool's section opened ([`Shell::reveal`]),
    /// as Shift-click on a step asks; returns the registry action its ↺ or ⋯ ran, Reset Edit
    /// or one of its items, run as its button runs it. The rocker's toggle is sent as its
    /// tool's rocker's change ([`edit_tab`](crate::app::tools_panel::edit_tab)).
    pub(crate) fn history_asked(
        &mut self,
        pressed: Vec<tool_panel::header::Pressed>,
        actions: &[history::Pressed],
        ctx: &egui::Context,
    ) -> Option<ActionId> {
        let mut run = None;
        for pressed in pressed {
            match pressed {
                tool_panel::header::Pressed::Toggle => {
                    self.toggle_section(&history::declared().tool, false)
                }
                tool_panel::header::Pressed::Run(id) => run = Some(id),
                tool_panel::header::Pressed::Tab(_)
                | tool_panel::header::Pressed::Reset
                | tool_panel::header::Pressed::AutoAdjust
                | tool_panel::header::Pressed::Own(_)
                | tool_panel::header::Pressed::Preset(_) => {}
            }
        }
        for action in actions {
            if let history::Pressed::Open(tool) = action {
                self.reveal(tool, ctx);
                ctx.request_repaint();
            }
        }
        run
    }

    /// A History step's menu (decision 91; `menus::Place::Step`): opened where a step's line
    /// asked for it this frame in `actions`, drawn while open, its items enabled from `state`
    /// with what each can do on the step in `history` (`history::stepping`), for the photo
    /// `photo` it opens on ([`context_popup`]). Returns the one command its choice sends, the
    /// step its target: Go to Step `GoTo`, Compress up to Here `Compress { up_to }` and
    /// Truncate after Here `Truncate { after }`, which the session refuses where the step
    /// has gone by then; Show Tool reveals the step's tool, as Shift-click does, and sends
    /// nothing ([`Shell::reveal`]). A choice its step no longer takes, the history having
    /// changed under the menu, does nothing.
    pub(crate) fn step_menu(
        &mut self,
        ctx: &egui::Context,
        actions: &[history::Pressed],
        history: Option<&History>,
        state: &State,
        photo: Option<&Path>,
    ) -> Option<Command> {
        let id = egui::Id::unique("history step menu");
        let kept = id.with("step");
        let asked = actions.iter().find_map(|action| match action {
            history::Pressed::Menu(menu) => Some(*menu),
            _ => None,
        });
        if let Some(asked) = asked {
            ctx.data_mut(|d| d.insert_temp(kept, asked));
        }
        let menu = asked.or_else(|| ctx.data(|d| d.get_temp::<history::StepMenu>(kept)))?;
        let state = State {
            step: history::stepping(history, menu.step, menu.tool.is_some()),
            ..*state
        };
        let opened = asked.map(|asked| Opened {
            place: menus::Place::Step,
            target: menus::Target::Step {
                number: asked.number,
            },
            anchor: egui::Rect::from_min_size(asked.at, egui::Vec2::ZERO),
            opener: Some(asked.line),
        });
        let chosen = context_popup(ctx, id, opened, self.bound(), &state, photo);
        let action = chosen
            .and_then(|id| self.registry.action(id))
            .filter(|a| a.enabled(&state));
        let Some(Emit::Intent(Intent::HistoryStep(item))) = action.map(|a| &a.emits) else {
            return None;
        };
        let step = Some(menu.step);
        match item {
            StepItem::GoTo => Some(Command::GoTo { step }),
            StepItem::ShowTool => {
                if let Some(tool) = menu.tool {
                    self.reveal(tool, ctx);
                    ctx.request_repaint();
                }
                None
            }
            StepItem::Compress => Some(Command::Compress { up_to: step }),
            StepItem::Truncate => Some(Command::Truncate { after: step }),
        }
    }
}
