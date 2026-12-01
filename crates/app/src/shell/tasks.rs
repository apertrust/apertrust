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

//! Task windows as the shell opens and follows them (decisions 85, 113 and 114;
//! `docs/gui.md`, Task windows): Import asked for with what it opens with, a task in a
//! window of its own or inside the main window, and what a task asks for as it runs. The
//! windows themselves are [`crate::task`]'s.

use std::path::Path;

use apertrust_engine::session::Places;
use eframe::egui;

use super::Ask;
use crate::{Shell, dialog_host, export, import, jobs, library, task};

impl Shell {
    /// Asks for the Import window (decisions 85, 86 and 113) with the import settings kept,
    /// its tool's groups as the person left them, the keys `--conf` gives, Source's place
    /// and folder last used and the recent folders for Folder's ⌄, which the app opens
    /// ([`App::open_task`](crate::App::open_task)), choosing the card Open Import opens it for, else the card
    /// marked. It never acts on what is open, one photo and folder mode alike, but
    /// `$(FOLDER.OPEN)` is the folder the Browser shows.
    pub(crate) fn open_import(&mut self) {
        let places = Places {
            open_folder: self.folder_open.clone(),
            ..export::places()
        };
        let settings = self.import.settings(places);
        let groups = (self
            .groups
            .get(apertrust_tools::utility::import::ID)
            .cloned())
        .unwrap_or_default();
        let recents = (self.recent_folders().into_iter())
            .map(|recent| import::tool::Recent {
                path: recent.path.to_owned(),
                failed: match recent.missing {
                    Some(library::Missing::Failed(why)) => Some(why.to_owned()),
                    _ => None,
                },
                gone: recent.missing == Some(library::Missing::Gone),
            })
            .collect();
        let marked = self.card.as_ref().map(|card| card.mount_point.as_path());
        let card = self.card_come.as_deref().or(marked);
        let tool = import::tool::Tool::new(settings)
            .groups(groups)
            .given(self.import_given.iter().cloned())
            .source(&self.import.place, &self.import.folder)
            .card(card)
            .recents(recents);
        let sheet = import::ImportSheet::with(None, tool);
        self.ask(Ask::Task(Box::new(sheet)));
    }

    /// The task window for `content` (decision 113), sending through `send`: drawn with the
    /// settings as it opens, its column on the Tools panel's side at its kept width, opening
    /// at the size it was left at, else at its share of the main window, `ctx`'s, held to
    /// the monitor and its least ([`task::opening_size`]). winit gives no work area, so the
    /// monitor's size stands in for it.
    pub(crate) fn task_window(
        &self,
        content: Box<dyn task::Content>,
        send: task::Sender,
        ctx: &egui::Context,
    ) -> task::TaskWindow {
        let place = self.task_place();
        let main = ctx.content_rect().size();
        let monitor = ctx.input(|i| i.viewport().monitor_size);
        let strip = if dialog_host::platform::draws_frame(ctx.os()) {
            dialog_host::FRAME
        } else {
            0.0
        };
        let kept = self.import_window.size.map(egui::Vec2::from);
        let size = task::opening_size(main, monitor, kept, content.least(), strip);
        task::TaskWindow::new(content, send, self.to_settings(ctx), place, size)
    }

    /// Where a task's column is, in either form: on the Tools panel's side at its kept
    /// width, its footer's buttons in this desktop's order.
    fn task_place(&self) -> task::Place {
        task::Place {
            column: self.sheet_column,
            at_start: self.panel_position.at_start(),
            order: self.sheet_order,
        }
    }

    /// Opens `content` inside the main window, `ctx`'s (decision 114), sending through
    /// `send`, drawn with the settings as it opens, `still` where the system asks for
    /// reduced motion. Returns its open flag.
    pub(crate) fn open_inside(
        &mut self,
        content: Box<dyn task::Content>,
        send: task::Sender,
        still: bool,
        ctx: &egui::Context,
    ) -> std::rc::Rc<std::cell::Cell<bool>> {
        let (place, settings) = (self.task_place(), self.to_settings(ctx));
        let inside = task::Inside::new(content, send, settings, place, still, ctx);
        let open = inside.open();
        self.inside = Some(inside);
        // Asked after the frame drew, it is drawn from the next.
        ctx.request_repaint();
        open
    }

    /// Closes the task inside the main window, if one is, sending what it sends as it goes
    /// and giving the focus back to what opened it. Returns whether one was open.
    pub(crate) fn close_inside(&mut self, ctx: &egui::Context) -> bool {
        let Some(inside) = self.inside.take() else {
            return false;
        };
        inside.close(ctx);
        true
    }

    /// Draws the task inside the main window, if one is, over the window below the
    /// Toolbar, `toolbar` (decision 114), doing what it asked as it asks, the job it
    /// started noted in this frame, and closing it as it asks.
    pub(crate) fn show_inside(
        &mut self,
        ctx: &egui::Context,
        toolbar: egui::Rect,
        jobs: &mut jobs::Mirror,
    ) {
        let Some(inside) = self.inside.as_mut() else {
            return;
        };
        let window = ctx.content_rect();
        let below =
            egui::Rect::from_min_max(egui::pos2(window.left(), toolbar.bottom()), window.max);
        let id = inside.id();
        let (asked, closed) = inside.show(ctx, below);
        for asked in asked {
            self.task_asked(id, asked, jobs);
        }
        if closed {
            self.close_inside(ctx);
        }
    }

    /// Notes the job a task window started, by its command's number (decision 85): quitting
    /// waits for it, its jobs window opens as it is added, and the photos it lands are kept
    /// for its destination to open as it ends.
    pub(crate) fn note_started(&mut self, number: u64, jobs: &mut jobs::Mirror) {
        self.landed.insert(number, Vec::new());
        jobs.starting(number);
    }

    /// Does what a task window asked (decision 113), `task` its id: writes its settings at
    /// once with no history step, keeps its tool's groups open or closed and its column's
    /// width, notes a job it started, and asks for the folder chooser on its window, which
    /// opens a later frame, once the disk has said what of its start is there; keeps the
    /// size its window was left at in whole points, as the schema has it.
    pub(crate) fn task_asked(
        &mut self,
        task: &'static str,
        asked: task::Asked,
        jobs: &mut jobs::Mirror,
    ) {
        match asked {
            task::Asked::Settings(settings) => {
                for (key, value) in &settings {
                    self.import.set(key, value);
                }
            }
            task::Asked::Groups(groups) => {
                let kept = self.groups.entry(task.to_owned()).or_default();
                for (group, open) in groups {
                    kept.insert(group.to_owned(), open);
                }
            }
            task::Asked::Column(width) => self.sheet_column = width,
            task::Asked::Started(number) => self.note_started(number, jobs),
            task::Asked::ChooseFolder(start) => {
                let start = start.as_deref().map(Path::display);
                let start = start.map(|s| s.to_string()).unwrap_or_default();
                self.ask(Ask::ImportFolder(start));
            }
            task::Asked::Sized(size) => {
                self.import_window.size = Some([size.x.round(), size.y.round()]);
            }
        }
    }
}
